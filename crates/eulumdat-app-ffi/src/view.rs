//! The GPU for a view of the app (the Light scene's tracer, the globe): its
//! surface, adapter, device and queue. On Apple the view is a `CAMetalLayer`
//! (Metal); on Android an `ANativeWindow` (`NativeSurface.windowOf` in the
//! app), drawn with Vulkan, or with GL where Vulkan gives no adapter for the
//! window. One backend at a time: with Vulkan and GL in one instance the
//! adapter picked could be one the surface was not made for ("In
//! Surface::configure: Invalid surface" on the Android emulator).

/// What a view draws with.
pub(crate) struct ViewGpu {
    pub surface: wgpu::Surface<'static>,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// The backends tried, in order.
#[cfg(not(target_os = "android"))]
const BACKENDS: &[wgpu::Backends] = &[wgpu::Backends::METAL];
#[cfg(target_os = "android")]
const BACKENDS: &[wgpu::Backends] = &[wgpu::Backends::VULKAN, wgpu::Backends::GL];

/// The GPU for the view at `handle` (a layer / window pointer); `label`
/// names the device. The adapter's own limits are asked for: wgpu's
/// defaults want 16 inter-stage variables, iOS GPUs offer 15.
///
/// # Safety
///
/// `handle` is a live `CAMetalLayer` / `ANativeWindow` that stays alive
/// until the returned surface is dropped.
pub(crate) unsafe fn open(handle: u64, label: &'static str) -> Result<ViewGpu, String> {
    if handle == 0 {
        return Err("no view".into());
    }
    let mut last = String::from("no GPU");
    for backends in BACKENDS {
        let mut desc = instance_descriptor();
        desc.backends = *backends;
        let instance = wgpu::Instance::new(desc);
        // SAFETY: as the caller promises
        let surface = match unsafe { instance.create_surface_unsafe(target(handle)) } {
            Ok(surface) => surface,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })) {
                Ok(adapter) => adapter,
                Err(e) => {
                    last = e.to_string();
                    continue;
                }
            };
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some(label),
            required_limits: adapter.limits(),
            ..Default::default()
        })) {
            Ok((device, queue)) => {
                return Ok(ViewGpu {
                    surface,
                    adapter,
                    device,
                    queue,
                })
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

#[cfg(not(target_os = "android"))]
fn instance_descriptor() -> wgpu::InstanceDescriptor {
    wgpu::InstanceDescriptor::new_without_display_handle()
}

/// Android's GL backend makes its EGL surface on the display the instance
/// knows: there is one, with no data of its own.
#[cfg(target_os = "android")]
fn instance_descriptor() -> wgpu::InstanceDescriptor {
    #[derive(Debug)]
    struct AndroidDisplay;
    impl raw_window_handle::HasDisplayHandle for AndroidDisplay {
        fn display_handle(
            &self,
        ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
            Ok(raw_window_handle::DisplayHandle::android())
        }
    }
    wgpu::InstanceDescriptor::new_with_display_handle(Box::new(AndroidDisplay))
}

#[cfg(not(target_os = "android"))]
fn target(layer: u64) -> wgpu::SurfaceTargetUnsafe {
    wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer as usize as *mut std::ffi::c_void)
}

#[cfg(target_os = "android")]
fn target(window: u64) -> wgpu::SurfaceTargetUnsafe {
    use raw_window_handle::{
        AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    // (`open` refused 0)
    let window =
        std::ptr::NonNull::new(window as usize as *mut std::ffi::c_void).expect("a window pointer");
    wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
        raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(window)),
    }
}
