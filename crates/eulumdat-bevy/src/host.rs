//! A Bevy app of this crate inside a host application's window or view
//! (feature `host`): `DefaultPlugins` without winit, the host's window as
//! Bevy's primary window, driven by the host (one [`HostedApp::frame`] per
//! display refresh) and fed the host's input as Bevy's own messages.
//!
//! The native Candelabra apps use it: the Apple app through
//! eulumdat-app-ffi (its `UIView` / `NSView`), the desktop app with a winit
//! window of its own event loop. A Bevy app belongs to the thread that made
//! it (non-send resources): every call from that thread.

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::ButtonState;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{
    CursorMoved, ExitCondition, PrimaryWindow, RawHandleWrapper, RawHandleWrapperHolder,
    WindowResolution, WindowWrapper,
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

pub use bevy::app::App;
pub use bevy::window::RawHandleWrapper as WindowHandles;

/// How the host wants the app made.
#[derive(Clone, Debug, Default)]
pub struct HostOptions {
    /// The folder of the app's files (Bevy's asset folder).
    pub assets: Option<String>,
    /// WebGPU's features and limits (as in a browser).
    pub webgpu: bool,
    /// Limits the host chose for its GPU (an Apple3 GPU without read-write
    /// `R32Float` storage textures: no occlusion culling).
    pub limits: Option<bevy::render::settings::WgpuLimits>,
    /// Meshes batched on the CPU.
    pub no_gpu_preprocessing: bool,
    /// No multisampling.
    pub msaa_off: bool,
    /// Bevy's log subscriber (global: the first app of a process only, and
    /// not where the host logs itself).
    pub log: bool,
}

/// Puts the host's window on the primary window before the renderer starts
/// (it reads the handle once, while its plugin is added), as winit does.
struct HostWindowPlugin(RawHandleWrapper);

impl Plugin for HostWindowPlugin {
    fn build(&self, app: &mut App) {
        let world = app.world_mut();
        let mut q =
            world.query_filtered::<(Entity, &RawHandleWrapperHolder), With<PrimaryWindow>>();
        let Ok((entity, holder)) = q.single(world) else {
            return;
        };
        let holder = holder.clone();
        *holder.0.lock().unwrap() = Some(self.0.clone());
        world.entity_mut(entity).insert(self.0.clone());
    }
}

fn msaa_off(mut commands: Commands, cameras: Query<Entity, Added<Camera>>) {
    for c in &cameras {
        commands.entity(c).insert(bevy::render::view::Msaa::Off);
    }
}

/// A Bevy app in the host's window.
pub struct HostedApp {
    pub app: App,
    window: Entity,
    pub frames: u64,
    pub last_frame_ms: f64,
}

impl HostedApp {
    /// The app for a window of the host's own (a winit window: anything
    /// with a window and a display handle).
    pub fn for_window<W>(
        window: W,
        size: (u32, u32, f32),
        options: &HostOptions,
        add: impl FnOnce(&mut App),
    ) -> Result<Self, String>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let handle =
            RawHandleWrapper::new(&WindowWrapper::new(window)).map_err(|e| e.to_string())?;
        Self::new(handle, size, options, add)
    }

    /// The app for the window behind `handle` (`width` × `height` pixels at
    /// `scale` pixels per point); `add` puts the tool's plugins in.
    pub fn new(
        handle: RawHandleWrapper,
        (width, height, scale): (u32, u32, f32),
        options: &HostOptions,
        add: impl FnOnce(&mut App),
    ) -> Result<Self, String> {
        let mut resolution = WindowResolution::new(width.max(1), height.max(1));
        resolution.set_scale_factor(scale.max(0.5));
        let window = Window {
            resolution,
            present_mode: bevy::window::PresentMode::Fifo,
            ..default()
        };
        let mut plugins = DefaultPlugins
            .build()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .set(WindowPlugin {
                primary_window: Some(window),
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            })
            .add_before::<RenderPlugin>(HostWindowPlugin(handle));
        // Another crate in the build may turn Bevy's winit on (gldf-bevy's
        // viewer binary needs it, and features are one set per build): the
        // host has the event loop, Bevy must not make a second one.
        #[cfg(feature = "winit")]
        {
            plugins = plugins.disable::<bevy::winit::WinitPlugin>();
        }
        if let Some(folder) = &options.assets {
            plugins = plugins.set(bevy::asset::AssetPlugin {
                file_path: folder.clone(),
                ..default()
            });
        }
        if options.webgpu || options.limits.is_some() {
            let mut settings = bevy::render::settings::WgpuSettings::default();
            if options.webgpu {
                settings.priority = bevy::render::settings::WgpuSettingsPriority::WebGPU;
            }
            settings.constrained_limits = options.limits.clone();
            plugins = plugins.set(RenderPlugin {
                render_creation: settings.into(),
                ..default()
            });
        }
        if options.no_gpu_preprocessing {
            plugins = plugins.set(bevy::pbr::PbrPlugin {
                use_gpu_instance_buffer_builder: false,
                ..default()
            });
        }
        if !options.log {
            plugins = plugins.disable::<LogPlugin>();
        }
        let mut app = App::new();
        app.add_plugins(plugins);
        add(&mut app);
        if options.msaa_off {
            app.add_systems(Update, msaa_off);
        }
        // the renderer comes up asynchronously
        while app.plugins_state() == PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
        let window = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<Entity, With<PrimaryWindow>>();
            q.single(world).map_err(|e| format!("no window: {e}"))?
        };
        Ok(Self {
            app,
            window,
            frames: 0,
            last_frame_ms: 0.0,
        })
    }

    /// One display refresh: update, render, present.
    pub fn frame(&mut self) {
        let t = std::time::Instant::now();
        self.app.update();
        self.frames += 1;
        self.last_frame_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    /// The window's new size in pixels.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        if let Some(mut w) = self.app.world_mut().get_mut::<Window>(self.window) {
            w.resolution.set_scale_factor(scale.max(0.5));
            w.resolution
                .set_physical_resolution(width.max(1), height.max(1));
        }
    }

    /// The pointer is at (x, y) points from the top left (bevy_ui's buttons
    /// and sliders follow it).
    pub fn pointer(&mut self, x: f32, y: f32) {
        let window = self.window;
        let world = self.app.world_mut();
        let position = Vec2::new(x, y);
        if let Some(mut w) = world.get_mut::<Window>(window) {
            w.set_cursor_position(Some(position));
        }
        world.write_message(CursorMoved {
            window,
            position,
            delta: None,
        });
    }

    /// A mouse button went down or up: 0 left, 1 right, 2 middle.
    pub fn button(&mut self, index: u8, pressed: bool) {
        let button = match index {
            0 => MouseButton::Left,
            1 => MouseButton::Right,
            _ => MouseButton::Middle,
        };
        let window = self.window;
        self.app.world_mut().write_message(MouseButtonInput {
            button,
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            window,
        });
    }

    /// The mouse moved by (dx, dy) points (drags turn the camera).
    pub fn motion(&mut self, dx: f32, dy: f32) {
        self.app.world_mut().write_message(MouseMotion {
            delta: Vec2::new(dx, dy),
        });
    }

    /// The wheel turned by `lines` (> 0 away from the user).
    pub fn wheel(&mut self, lines: f32) {
        let window = self.window;
        self.app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: lines,
            window,
            phase: TouchPhase::Moved,
        });
    }

    /// A key went down or up: `code` as the web names it ([`key_code`]).
    pub fn key(&mut self, code: &str, pressed: bool) {
        let Some(key_code) = key_code(code) else {
            return;
        };
        let window = self.window;
        self.app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            text: None,
            repeat: false,
            window,
        });
    }

    /// Save the next frame as a PNG at `path` (written a few frames later).
    pub fn screenshot(&mut self, path: String) {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        self.app
            .world_mut()
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
}

/// A key as the web's `KeyboardEvent.code` (and winit's key codes) name it:
/// `KeyW`, `Digit1`, `Space`, `ArrowUp`, `BracketLeft`, `Minus`, `Equal` …
pub fn key_code(code: &str) -> Option<KeyCode> {
    const LETTERS: [KeyCode; 26] = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if let Some(rest) = code.strip_prefix("Key") {
        let mut chars = rest.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            let i = (c.to_ascii_uppercase() as u8).checked_sub(b'A')? as usize;
            return LETTERS.get(i).copied();
        }
    }
    if let Some(d) = code
        .strip_prefix("Digit")
        .and_then(|d| d.parse::<usize>().ok())
    {
        return DIGITS.get(d).copied();
    }
    Some(match code {
        "Space" => KeyCode::Space,
        "ArrowUp" => KeyCode::ArrowUp,
        "ArrowDown" => KeyCode::ArrowDown,
        "ArrowLeft" => KeyCode::ArrowLeft,
        "ArrowRight" => KeyCode::ArrowRight,
        "BracketLeft" => KeyCode::BracketLeft,
        "BracketRight" => KeyCode::BracketRight,
        "Minus" => KeyCode::Minus,
        "Equal" => KeyCode::Equal,
        "Comma" => KeyCode::Comma,
        "Period" => KeyCode::Period,
        "Escape" => KeyCode::Escape,
        "Enter" => KeyCode::Enter,
        "Tab" => KeyCode::Tab,
        "ShiftLeft" => KeyCode::ShiftLeft,
        "ShiftRight" => KeyCode::ShiftRight,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_key_names() {
        assert_eq!(key_code("KeyW"), Some(KeyCode::KeyW));
        assert_eq!(key_code("Digit4"), Some(KeyCode::Digit4));
        assert_eq!(key_code("Space"), Some(KeyCode::Space));
        assert_eq!(key_code("BracketLeft"), Some(KeyCode::BracketLeft));
        assert_eq!(key_code("KeyWW"), None);
        assert_eq!(key_code("F13"), None);
    }
}
