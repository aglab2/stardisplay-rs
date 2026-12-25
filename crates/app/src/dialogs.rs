use eframe::egui::{
    Button, CentralPanel, ColorImage, ComboBox, Context, DragValue, Grid, Image, ScrollArea, Slider, TextEdit,
    TextWrapMode, TextureHandle, TextureOptions, Ui, Vec2, ViewportBuilder, ViewportId, vec2,
};
use stardisplay_core::edit::{SaveEdit, Warp};
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Course, Icons, Layout, Line, Side, StarData};

use crate::files::Files;
use crate::session::{Command, Display, Target};
use crate::sync::{Address, Status};
use crate::update::Release;

#[rustfmt::skip]
const FLAGS: [[&str; 8]; 3] = [
    [
        "Cap stolen by snowman", "Cap stolen by Klepto", "Cap stolen by Ukiki", "Cap stolen by Mr Blizzard",
        "3rd floor (50 star) door", "Unused", "Unused", "Unused",
    ],
    [
        "Unknown [BitFS]", "Water level outside", "Princess secret slide door", "Whomp's Fortress door",
        "Cool, Cool Mountain door", "Jolly Roger Bay door", "Bowser in the dark world door",
        "Bowser in the fire sea door",
    ],
    [
        "Valid game (Game is empty otherwise)", "Wing cap switch", "Metal cap switch", "Vanish cap switch",
        "Bowser in the dark world key", "Bowser in the fire sea key", "Basement door open", "2nd floor door open",
    ],
];
#[rustfmt::skip]
const DESTINATIONS: [(&str, u8); 31] = [
    ("Course 1", 0x09), ("Course 2", 0x18), ("Course 3", 0x0c), ("Course 4", 0x05), ("Course 5", 0x04),
    ("Course 6", 0x07), ("Course 7", 0x16), ("Course 8", 0x08), ("Course 9", 0x17), ("Course 10", 0x0a),
    ("Course 11", 0x0b), ("Course 12", 0x24), ("Course 13", 0x0d), ("Course 14", 0x0e), ("Course 15", 0x0f),
    ("Bowser 1", 0x11), ("Fight 1", 0x1e), ("Bowser 2", 0x13), ("Fight 2", 0x21), ("Bowser 3", 0x15),
    ("Fight 3", 0x22), ("Peach Slide", 0x1b), ("Metal Cap", 0x1c), ("Wing Cap", 0x1d), ("Vanish Cap", 0x12),
    ("Rainbow", 0x1f), ("Aquarium", 0x14), ("\"The End\"", 0x19), ("Castle Grounds", 0x10), ("Inside Castle", 0x06),
    ("Castle Courtyard", 0x1a),
];
const FIRST_OFFSET: u32 = 8;
#[rustfmt::skip]
const OFFSETS: [&str; 29] = [
    "Overworld", "Flags 1", "Flags 2", "Flags 3", "Course 1", "Course 2", "Course 3", "Course 4", "Course 5",
    "Course 6", "Course 7", "Course 8", "Course 9", "Course 10", "Course 11", "Course 12", "Course 13", "Course 14",
    "Course 15", "Bowser 1", "Bowser 2", "Bowser 3", "Peach Slide", "Metal Cap", "Wing Cap", "Vanish Cap", "Rainbow",
    "Aquarium", "\"The End\"",
];
const HIGHLIGHTS: [(&str, u8); 6] = [
    ("Nothing", 0),
    ("Wing Cap", 1 << 1),
    ("Metal Cap", 1 << 2),
    ("Vanish Cap", 1 << 3),
    ("Bowser 1 Key", 1 << 4 | 1 << 6),
    ("Bowser 2 Key", 1 << 5 | 1 << 7),
];
const FLAGS_OFFSET: u32 = 11;
const NEW_COURSE_MASK: u8 = 0x7f;

pub fn child_window(ctx: &Context, name: &str, title: &str, size: Vec2, mut add: impl FnMut(&mut Ui)) -> bool {
    let builder = ViewportBuilder::default().with_title(title).with_inner_size(size).with_app_id("stardisplay");
    ctx.show_viewport_immediate(ViewportId::from_hash_of(name), builder, |ui, _| {
        CentralPanel::default().show(ui, &mut add);
        ui.input(|input| input.viewport().close_requested())
    })
}

pub struct LineEditor {
    side: Side,
    row: usize,
    text_only: bool,
    course: Course,
    stars: StarData,
    stars_shown: u8,
}

impl LineEditor {
    pub fn new(layout: &Layout, side: Side, row: usize) -> Option<Self> {
        let (text_only, course) = match layout.line(side, row)? {
            Line::Text(text) => (true, Course::new(text, 0, NEW_COURSE_MASK)),
            Line::Course(course) => (false, course),
        };
        let stars = course.stars().unwrap_or_default();
        Some(Self { side, row, text_only, course, stars, stars_shown: layout.stars_shown })
    }

    fn line(&self) -> Line {
        if self.text_only {
            return Line::Text(self.course.label.clone());
        }
        let mut course = self.course.clone();
        match course.data.first_mut() {
            Some(stars) => *stars = self.stars,
            None => course.data.push(self.stars),
        }
        Line::Course(course)
    }

    pub fn show(&mut self, ctx: &Context, files: &Files) -> bool {
        let mut done = false;
        let closed = child_window(ctx, "line editor", "Edit Line", vec2(330.0, 250.0), |ui| {
            ui.add(TextEdit::singleline(&mut self.course.label).desired_width(f32::INFINITY));
            ui.checkbox(&mut self.text_only, "Text Only");
            ui.add_enabled_ui(!self.text_only, |ui| self.course_fields(ui));
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Stars per row");
                ui.add(DragValue::new(&mut self.stars_shown).range(1..=8));
            });
            if ui.button("Save").clicked() {
                let (side, row, line, stars_shown) = (self.side, self.row, self.line(), self.stars_shown);
                files.edit(move |layout| {
                    layout.set_line(side, row, line);
                    layout.stars_shown = stars_shown;
                    Ok(())
                });
                done = true;
            }
        });
        done || closed
    }

    fn course_fields(&mut self, ui: &mut Ui) {
        let known = |offset: u32| OFFSETS.get(offset.checked_sub(FIRST_OFFSET)? as usize).copied();
        ui.checkbox(&mut self.course.extra_icon, "Use extra star icon");
        ui.horizontal(|ui| {
            ui.label("Stars");
            ComboBox::from_id_salt("offset").selected_text(known(self.stars.offset).unwrap_or("Other")).show_ui(
                ui,
                |ui| {
                    for (offset, name) in (FIRST_OFFSET..).zip(OFFSETS) {
                        ui.selectable_value(&mut self.stars.offset, offset, name);
                    }
                },
            );
            ui.add(DragValue::new(&mut self.stars.offset));
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Highlight");
            let current = HIGHLIGHTS.iter().find(|(_, mask)| *mask == self.course.highlight.mask);
            ComboBox::from_id_salt("highlight").selected_text(current.map_or("Other", |(name, _)| name)).show_ui(
                ui,
                |ui| {
                    for (name, mask) in HIGHLIGHTS {
                        if ui.selectable_label(mask == self.course.highlight.mask, name).clicked() {
                            self.course.highlight.mask = mask;
                            if mask != 0 {
                                self.course.highlight.offset = FLAGS_OFFSET;
                            }
                        }
                    }
                },
            );
            ui.add(DragValue::new(&mut self.course.highlight.offset));
        });
        bits(ui, &mut self.course.highlight.mask, |bit| (bit + 1).to_string());
    }
}

fn bits(ui: &mut Ui, byte: &mut u8, name: impl Fn(u8) -> String) {
    Grid::new("bits").show(ui, |ui| {
        for bit in 0..8 {
            let mut set = *byte & 1 << bit != 0;
            if ui.checkbox(&mut set, name(bit)).changed() {
                *byte ^= 1 << bit;
            }
            if bit % 4 == 3 {
                ui.end_row();
            }
        }
    });
}

pub struct FlagsEditor {
    target: Target,
    before: [u8; 3],
    flags: [u8; 3],
}

impl FlagsEditor {
    pub fn new(display: &Display) -> Self {
        let flags = display.save.flags();
        Self { target: display.target, before: flags, flags }
    }

    pub fn show(&mut self, ctx: &Context, files: &Files) -> bool {
        let mut done = false;
        let closed = child_window(ctx, "flags", "Flags", vec2(830.0, 250.0), |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for (names, byte) in FLAGS.into_iter().zip(&mut self.flags) {
                    ui.vertical(|ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                        for (bit, name) in names.into_iter().enumerate() {
                            let mut set = *byte & 1 << bit != 0;
                            if ui.checkbox(&mut set, name).changed() {
                                *byte ^= 1 << bit;
                            }
                        }
                    });
                }
            });
            ui.add_space(8.0);
            if ui.button("Save").clicked() {
                let changed = [0, 1, 2].map(|at| self.before[at] ^ self.flags[at]);
                files.send(Command::EditSave { target: self.target, edit: SaveEdit::ToggleFlags(changed) });
                done = true;
            }
        });
        done || closed
    }
}

pub struct WarpWindow {
    pub warp: Warp,
}

impl WarpWindow {
    pub fn show(&mut self, ctx: &Context) -> Option<bool> {
        let mut go = false;
        let closed = child_window(ctx, "warp", "Warp To", vec2(260.0, 110.0), |ui| {
            let known = DESTINATIONS.iter().find(|(_, level)| *level == self.warp.level);
            ComboBox::from_id_salt("level").selected_text(known.map_or("", |(name, _)| name)).show_ui(ui, |ui| {
                for (name, level) in DESTINATIONS {
                    ui.selectable_value(&mut self.warp.level, level, name);
                }
            });
            for (name, value) in [("Warp ID", &mut self.warp.node), ("Area ID", &mut self.warp.area)] {
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(value));
                    ui.label(name);
                });
            }
            go = ui.add_enabled(known.is_some(), Button::new("OK")).clicked();
        });
        if go { Some(true) } else { closed.then_some(false) }
    }
}

pub fn sync_window(ctx: &Context, address: &mut Address, files: &Files, paused: Option<&str>) -> bool {
    let status = files.room.borrow().clone();
    child_window(ctx, "sync", "Sync", vec2(300.0, 230.0), |ui| {
        ui.add_enabled_ui(status == Status::Outside, |ui| {
            Grid::new("address").show(ui, |ui| {
                for (name, value, hidden) in [
                    ("Server", &mut address.server, false),
                    ("Port", &mut address.port, false),
                    ("Password", &mut address.password, true),
                    ("Category", &mut address.category, false),
                ] {
                    ui.label(name);
                    ui.add_sized([180.0, 20.0], TextEdit::singleline(value).password(hidden));
                    ui.end_row();
                }
            });
        });
        ui.add_space(8.0);
        if status == Status::Outside {
            if ui.add_enabled(!address.category.is_empty(), Button::new("Login")).clicked() {
                files.join(address.clone());
            }
        } else if ui.button("Stop").clicked() {
            files.send(Command::LeaveRoom);
        }
        ui.label(match &status {
            Status::Outside => String::new(),
            Status::Joining => "Logging in...".to_owned(),
            Status::Inside => match paused {
                Some(why) => format!("Logged in, but sharing is paused. {why}"),
                None => "Logged in".to_owned(),
            },
            Status::Disconnected(error) => format!("Not connected, trying again: {error}"),
        });
    })
}

pub enum UpdateAnswer {
    Update,
    NotNow,
    Skip,
}

pub fn ask_update(ctx: &Context, release: &Release) -> Option<UpdateAnswer> {
    let mut answer = None;
    let closed = child_window(ctx, "update", "Update", vec2(420.0, 300.0), |ui| {
        ui.label(format!("Star Display {} is available!", release.version));
        ui.separator();
        ScrollArea::vertical().max_height(190.0).auto_shrink(false).show(ui, |ui| ui.label(release.changes()));
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Update").clicked() {
                answer = Some(UpdateAnswer::Update);
            }
            if ui.button("Not now").clicked() {
                answer = Some(UpdateAnswer::NotNow);
            }
            if ui.button("Skip this version").clicked() {
                answer = Some(UpdateAnswer::Skip);
            }
        });
    });
    answer.or(closed.then_some(UpdateAnswer::NotNow))
}

pub struct Recolor {
    icons: Icons,
    hue: f64,
    preview: TextureHandle,
}

fn preview(icon: &Icon) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([icon.width() as usize, icon.height() as usize], icon.rgba())
}

impl Recolor {
    pub fn new(ctx: &Context, layout: &Layout) -> Self {
        let icons = layout.icons.clone();
        let texture = ctx.load_texture("recolor", preview(&icons.collected), TextureOptions::LINEAR);
        Self { hue: icons.collected.hue(), icons, preview: texture }
    }

    pub fn show(&mut self, ctx: &Context, files: &Files) -> bool {
        let mut done = false;
        let closed = child_window(ctx, "recolor", "Recolor", vec2(260.0, 225.0), |ui| {
            ui.vertical_centered(|ui| {
                ui.add(Image::new(&self.preview).fit_to_exact_size(vec2(160.0, 160.0)));
                if ui.add(Slider::new(&mut self.hue, 0.0..=1.0).text("Hue")).changed() {
                    self.preview.set(preview(&self.icons.collected.with_hue(self.hue)), TextureOptions::LINEAR);
                }
                if ui.button("Save").clicked() {
                    let hue = self.hue;
                    files.edit(move |layout| {
                        layout.icons = layout.icons.recolored(hue);
                        Ok(())
                    });
                    done = true;
                }
            });
        });
        done || closed
    }
}

pub fn ask<const N: usize>(ctx: &Context, title: &str, question: &str, answers: [&str; N]) -> Option<usize> {
    let mut answer = None;
    let closed = child_window(ctx, title, title, vec2(380.0, 130.0), |ui| {
        ui.label(question);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for (index, text) in answers.iter().enumerate() {
                if ui.button(*text).clicked() {
                    answer = Some(index);
                }
            }
        });
    });
    answer.or(closed.then_some(N))
}

#[cfg(test)]
mod tests {
    use stardisplay_core::levels;

    use super::*;

    #[test]
    fn every_level_can_be_reached() {
        for level in levels::LEVELS {
            assert_eq!(DESTINATIONS.iter().filter(|(_, id)| *id == level.id).count(), 1, "{}", level.name);
        }
        for (index, (_, level)) in DESTINATIONS.iter().take(15).enumerate() {
            assert_eq!(levels::by_id(*level).unwrap().save_offset, 12 + index as u32);
        }
    }
}
