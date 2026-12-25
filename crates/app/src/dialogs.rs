use eframe::egui::{
    CentralPanel, ColorImage, ComboBox, Context, DragValue, Grid, Image, Slider, TextEdit, TextureHandle,
    TextureOptions, Ui, Vec2, ViewportBuilder, ViewportId, vec2,
};
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Course, Icons, Layout, Line, Side, StarData};

use crate::files::Files;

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
        let closed = child_window(ctx, "line editor", "Edit Line", vec2(330.0, 330.0), |ui| {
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
        let closed = child_window(ctx, "recolor", "Recolor", vec2(260.0, 260.0), |ui| {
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
