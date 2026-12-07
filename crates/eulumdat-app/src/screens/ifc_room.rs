//! A room from an IFC building model (`eulumdat-ifc`), as a part of the
//! Interior designer: the user opens a file, picks a storey and a room and
//! takes its outline and height, the luminaires in it (positions, mounting
//! height, their photometry) and the exits.
//!
//! A fragment: on [`intent::TAKE_ROOM`] the designer takes
//! [`IfcRoom::choice`]. The model itself is kept nowhere: what a designer
//! takes goes into its own state and link. By itself the screen shows what
//! a model holds, and the photometry of the room's luminaires becomes the
//! app's luminaire.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::Eulumdat;
use eulumdat_ifc::{Building, RoomPlan};

use crate::app::Luminaire;
use crate::ui::{fill, Cx, Effect, Env, LinkPairs, Opt, Screen, Tone, Ui};

/// What the fragment asks its host to do.
pub mod intent {
    /// The planner takes the chosen room: the host reads
    /// [`super::IfcRoom::choice`].
    pub const TAKE_ROOM: &str = "take_room";
}

/// The files a building model comes in.
pub const IFC_FILES: [&str; 2] = [".ifc", ".ifcx"];
/// Most notes of a model that are listed.
const MAX_NOTES: usize = 40;

/// What a designer takes from the model.
#[derive(Clone, Debug, PartialEq)]
pub struct IfcRoomChoice {
    pub plan: RoomPlan,
    /// Place the luminaires where the model has them.
    pub luminaires: bool,
    /// Add the exits as emergency points.
    pub exits: bool,
    /// Open this photometry as the luminaire: (file name, LDT text).
    pub photometry: Option<(String, String)>,
}

/// What became of the file opened last.
#[derive(Clone, Debug, PartialEq)]
enum Status {
    Reading(String),
    Failed(String),
}

/// The most used photometry among a room's luminaires.
fn main_photometry(plan: &RoomPlan) -> Option<usize> {
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for l in plan.luminaires.iter().filter(|l| !l.emergency) {
        if let Some(p) = l.photometry {
            match counts.iter_mut().find(|c| c.0 == p) {
                Some(c) => c.1 += 1,
                None => counts.push((p, 1)),
            }
        }
    }
    counts.into_iter().max_by_key(|c| c.1).map(|c| c.0)
}

/// A room of a building model, to take into a design.
#[derive(Clone)]
pub struct IfcRoom {
    /// A designer takes the room.
    pub hosted: bool,
    building: Option<Arc<Building>>,
    file_name: String,
    /// The file the shell is reading (its token).
    reading: Option<String>,
    status: Option<Status>,
    /// The storey looked at (`None`: rooms without one), and the room.
    storey: Option<usize>,
    room: Option<usize>,
    /// What of the room is taken (where the room has it).
    pub use_luminaires: bool,
    pub use_exits: bool,
    pub use_photometry: bool,
    /// The room taken last (its name).
    applied: Option<String>,
    /// The chosen room in the designers' frame, and what it was made of
    /// (the model, the room).
    plan: Option<Arc<RoomPlan>>,
    plan_of: (usize, Option<usize>),
}

impl IfcRoom {
    /// Kept while its page was away, shown again: a file that was being
    /// read is not waited for.
    pub fn resumed(mut self) -> Self {
        if self.reading.take().is_some() {
            self.status = None;
        }
        self
    }

    fn new(hosted: bool) -> Self {
        Self {
            hosted,
            building: None,
            file_name: String::new(),
            reading: None,
            status: None,
            storey: None,
            room: None,
            use_luminaires: true,
            use_exits: true,
            use_photometry: true,
            applied: None,
            plan: None,
            plan_of: (0, None),
        }
    }

    /// The part of a designer.
    pub fn hosted() -> Self {
        Self::new(true)
    }

    /// The model read last.
    pub fn building(&self) -> Option<&Arc<Building>> {
        self.building.as_ref()
    }

    /// The chosen room in the designers' frame.
    pub fn plan(&self) -> Option<&Arc<RoomPlan>> {
        self.plan.as_ref()
    }

    /// What could not be read.
    pub fn error(&self) -> Option<&str> {
        match &self.status {
            Some(Status::Failed(error)) => Some(error),
            _ => None,
        }
    }

    /// What a designer takes: the chosen room, and what of it the planner
    /// wants.
    pub fn choice(&self) -> Option<IfcRoomChoice> {
        let (plan, building) = (self.plan.as_ref()?, self.building.as_ref()?);
        let photometry = self
            .use_photometry
            .then(|| main_photometry(plan))
            .flatten()
            .and_then(|p| building.photometries.get(p))
            .map(|ph| {
                let base = self
                    .file_name
                    .trim_end_matches(".ifc")
                    .trim_end_matches(".IFC");
                (format!("{base} · {}.ldt", ph.name.trim()), ph.ldt.clone())
            });
        Some(IfcRoomChoice {
            luminaires: self.use_luminaires && plan.luminaires.iter().any(|l| !l.emergency),
            exits: self.use_exits && plan.doors.iter().any(|d| d.exit),
            photometry,
            plan: plan.as_ref().clone(),
        })
    }

    /// The storeys that have rooms (`None`: rooms without a storey).
    fn storeys(&self) -> Vec<Option<usize>> {
        let mut list: Vec<Option<usize>> = Vec::new();
        for room in self.building.iter().flat_map(|b| b.rooms.iter()) {
            if !list.contains(&room.storey) {
                list.push(room.storey);
            }
        }
        list
    }

    /// A file was picked: the shell reads it.
    pub fn picked(&mut self, name: &str, token: &str, cx: &mut Cx<'_, Self>) {
        self.file_name = name.to_string();
        self.applied = None;
        self.status = Some(Status::Reading(name.to_string()));
        self.reading = Some(token.to_string());
        cx.effect(Effect::ReadFile {
            token: token.to_string(),
        });
    }

    /// The text of a model: read beside the UI (a building takes a
    /// moment), then its first room with luminaires is the one looked at.
    pub fn read(&mut self, name: &str, text: String, cx: &mut Cx<'_, Self>) {
        self.file_name = name.to_string();
        self.applied = None;
        self.status = Some(Status::Reading(name.to_string()));
        cx.spawn(
            "parse",
            move |_job| Building::parse(&text).map(Arc::new),
            |m, result, _| match result {
                Ok(building) => {
                    // the first room with luminaires, else the first room
                    let room = (!building.rooms.is_empty()).then(|| {
                        (0..building.rooms.len())
                            .find(|&i| building.luminaires_in(i).next().is_some())
                            .unwrap_or(0)
                    });
                    m.storey = room.and_then(|i| building.rooms[i].storey);
                    m.room = room;
                    m.building = Some(building);
                    m.status = None;
                }
                Err(error) => {
                    m.building = None;
                    m.room = None;
                    m.status = Some(Status::Failed(error));
                }
            },
        );
    }

    /// The planner takes the room: a host is told; by itself the room's
    /// photometry becomes the app's luminaire.
    fn take(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(choice) = self.choice() else {
            return;
        };
        self.applied = Some(choice.plan.name.clone());
        if self.hosted {
            cx.intent(intent::TAKE_ROOM);
        } else if let Some((name, ldt)) = &choice.photometry {
            if let Ok(ldt) = Eulumdat::parse(ldt) {
                cx.env.app.set_luminaire(Luminaire::from_ldt(name, ldt));
            }
        }
    }
}

impl Screen for IfcRoom {
    const ROUTE: &'static str = "ifc-room";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::new(false)
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {
        // the chosen room in the designers' frame (made once per choice)
        let of = (
            self.building
                .as_ref()
                .map_or(0, |b| Arc::as_ptr(b) as usize),
            self.room,
        );
        if of != self.plan_of {
            self.plan = match (&self.building, self.room) {
                (Some(b), Some(i)) if i < b.rooms.len() => Some(Arc::new(b.plan(i))),
                _ => None,
            };
            self.plan_of = of;
        }
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some(token) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        if bytes.is_empty() {
            self.status = Some(Status::Failed(self.file_name.clone()));
            return;
        }
        let file = self.file_name.clone();
        self.read(&file, String::from_utf8_lossy(&bytes).into_owned(), cx);
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.ifc;
        if !self.hosted {
            // (by itself a model can also be dropped on the screen)
            ui.screen()
                .title(&t.title)
                .accept(&IFC_FILES)
                .on_file(|m, file, cx| m.picked(file.name, file.token, cx));
        }
        ui.section("ifc", &t.title, |ui| {
            ui.hint(&t.intro).id("intro");
            ui.file_pick("open", &t.open)
                .accept(&IFC_FILES)
                .on_file(|m, file, cx| m.picked(file.name, file.token, cx));
            match &self.status {
                Some(Status::Reading(name)) => {
                    ui.hint(fill(&t.reading, &[("{name}", name.clone())]))
                        .id("status");
                }
                Some(Status::Failed(error)) => {
                    ui.notice("status", fill(&t.failed, &[("{error}", error.clone())]))
                        .tone(Tone::Error);
                }
                None => {}
            }
            let Some(b) = &self.building else {
                return;
            };
            // what the model holds
            ui.hint(format!(
                "{} · {}",
                self.file_name,
                fill(
                    &t.summary,
                    &[
                        ("{rooms}", b.rooms.len().to_string()),
                        ("{storeys}", b.storeys.len().max(1).to_string()),
                        ("{luminaires}", b.luminaires.len().to_string()),
                        ("{doors}", b.doors.len().to_string()),
                        ("{windows}", b.windows.len().to_string()),
                    ],
                )
            ))
            .id("file")
            .fact("rooms", b.rooms.len())
            .fact("luminaires", b.luminaires.len())
            .hook("ifc-file");
            // the storey, then a room of it
            let key = |storey: Option<usize>| storey.map_or("-".to_string(), |i| i.to_string());
            ui.choice(
                "storey",
                &t.storey,
                &key(self.storey),
                self.storeys()
                    .into_iter()
                    .map(|s| {
                        Opt::new(
                            key(s),
                            match s.and_then(|i| b.storeys.get(i)) {
                                Some(storey) => storey.name.clone(),
                                None => "–".to_string(),
                            },
                        )
                    })
                    .collect(),
            )
            .on_change(|m, key, _| {
                let storey = key.parse::<usize>().ok();
                m.storey = storey;
                m.room = m
                    .building
                    .as_ref()
                    .and_then(|b| b.rooms.iter().position(|r| r.storey == storey));
            });
            ui.choice(
                "room",
                &t.room,
                &self.room.map_or(String::new(), |i| i.to_string()),
                b.rooms
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.storey == self.storey)
                    .map(|(i, r)| Opt::new(i.to_string(), format!("{} · {:.1} m²", r.name, r.area)))
                    .collect(),
            )
            .hook("ifc-room-choice")
            .on_change(|m, key, _| m.room = key.parse().ok());
            if !b.warnings.is_empty() {
                ui.section("notes", &t.notes, |ui| {
                    for (i, warning) in b.warnings.iter().take(MAX_NOTES).enumerate() {
                        ui.hint(warning).id(&format!("n{i}"));
                    }
                    if b.warnings.len() > MAX_NOTES {
                        ui.hint(format!("… +{}", b.warnings.len() - MAX_NOTES))
                            .id("more");
                    }
                })
                .collapsible()
                .closed();
            }
            let Some(plan) = &self.plan else {
                return;
            };
            // what the room holds, and what of it is taken
            let normal = plan.luminaires.iter().filter(|l| !l.emergency).count();
            let with = plan
                .luminaires
                .iter()
                .filter(|l| !l.emergency && l.photometry.is_some())
                .count();
            let exits = plan.doors.iter().filter(|d| d.exit).count();
            ui.hint(fill(
                &t.room_info,
                &[
                    ("{area}", format!("{:.1}", plan.area)),
                    ("{height}", format!("{:.2}", plan.height)),
                ],
            ))
            .id("room_info");
            ui.hint(fill(
                &t.in_room,
                &[
                    ("{luminaires}", normal.to_string()),
                    ("{with}", with.to_string()),
                    ("{doors}", plan.doors.len().to_string()),
                    ("{exits}", exits.to_string()),
                    ("{windows}", plan.windows.len().to_string()),
                ],
            ))
            .id("in_room")
            .fact("luminaires", normal)
            .fact("exits", exits)
            .hook("ifc-in-room");
            if normal > 0 {
                ui.toggle(
                    "use_luminaires",
                    fill(&t.use_luminaires, &[("{n}", normal.to_string())]),
                    self.use_luminaires,
                )
                .on_change(|m, on, _| m.use_luminaires = on);
            }
            match main_photometry(plan).and_then(|i| b.photometries.get(i)) {
                Some(photometry) => {
                    ui.toggle(
                        "use_photometry",
                        fill(&t.use_photometry, &[("{name}", photometry.name.clone())]),
                        self.use_photometry,
                    )
                    .on_change(|m, on, _| m.use_photometry = on);
                }
                None if normal > 0 => {
                    ui.hint(&t.no_photometry).id("no_photometry");
                }
                None => {}
            }
            if exits > 0 {
                ui.toggle(
                    "use_exits",
                    fill(&t.use_exits, &[("{n}", exits.to_string())]),
                    self.use_exits,
                )
                .on_change(|m, on, _| m.use_exits = on);
            }
            ui.button("apply", &t.apply)
                .primary()
                .on_press(|m, cx| m.take(cx));
            if let Some(name) = &self.applied {
                ui.hint(fill(&t.applied, &[("{name}", name.clone())]))
                    .id("applied")
                    .tone(Tone::Good);
            }
        })
        .hook("ifc-room");
    }
}

#[cfg(test)]
mod tests;
