use eframe::egui::{
    self, Color32, Context, Event, FontId, MouseWheelUnit, RichText, Sense, Ui, Vec2, ViewportCommand, vec2,
};
use stardisplay_core::scene::{self, Input, Options, Scene};
use tokio::sync::{mpsc, watch};

use crate::painter::{self, Painter};
use crate::session::{Command, Display, State};

pub const DEFAULT_SIZE: Vec2 = vec2(360.0, 460.0);
const RESIZE_PAUSE: f64 = 0.2;
const POINTS_PER_ROW: f32 = 23.0;
const FILES: [&str; 4] = ["File A", "File B", "File C", "File D"];

pub struct Window {
    states: watch::Receiver<State>,
    commands: mpsc::UnboundedSender<Command>,
    painter: Painter,
    options: Options,
    height: HeightRequest,
    scrolled: f32,
}

impl Window {
    pub fn new(ctx: &Context, states: watch::Receiver<State>, commands: mpsc::UnboundedSender<Command>) -> Self {
        painter::install_font(ctx);
        ctx.set_visuals(egui::Visuals::dark());
        Self {
            states,
            commands,
            painter: Painter::new(ctx),
            options: Options::default(),
            height: HeightRequest::default(),
            scrolled: 0.0,
        }
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    fn display_scene(&self, ctx: &Context, display: &Display, width: f32) -> Scene {
        scene::build(&Input {
            layout: &display.layout,
            save: &display.save,
            others: None,
            collectables: display.collectables,
            level: display.level,
            last_star: &display.last_star,
            first_row: display.first_row,
            options: &self.options,
            font: painter::font_metrics(ctx),
            width,
        })
    }

    fn scroll(&mut self, ctx: &Context) {
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            if let Event::MouseWheel { unit, delta, .. } = event {
                self.scrolled -= match unit {
                    MouseWheelUnit::Line => delta.y,
                    MouseWheelUnit::Point => delta.y / POINTS_PER_ROW,
                    MouseWheelUnit::Page => delta.y * self.options.max_rows as f32,
                };
            }
        }
        let rows = self.scrolled.trunc();
        if rows != 0.0 {
            self.scrolled -= rows;
            self.send(Command::Scroll(rows as i32));
        }
    }

    fn menu(&self, ui: &mut Ui, slot: u8) {
        ui.menu_button("Game Edits", |ui| {
            ui.menu_button("Pick File", |ui| {
                for (index, name) in (0..).zip(FILES) {
                    if ui.radio(index == slot, name).clicked() {
                        self.send(Command::PickFile(index));
                        ui.close();
                    }
                }
            });
        });
        ui.menu_button("Advanced", |ui| {
            if ui.button("Reset Highlight").clicked() {
                self.send(Command::ResetHighlight);
                ui.close();
            }
        });
    }

    fn fit_height(&mut self, ctx: &Context, size: Vec2, height: f32) {
        let now = ctx.input(|input| input.time);
        match self.height.next(size.x, height.ceil(), now) {
            Fit::Done => {}
            Fit::Wait(seconds) => ctx.request_repaint_after_secs(seconds),
            Fit::Request(height) => ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(size.x, height))),
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let rect = ctx.content_rect();
        let canvas = ui.painter().with_clip_rect(rect);
        canvas.rect_filled(rect, 0.0, Color32::BLACK);
        let state = self.states.borrow_and_update().clone();
        let scene = match &state {
            State::Intro { intro, .. } => intro.scene(painter::font_metrics(&ctx), rect.width()),
            State::Display(display) => {
                self.painter.use_layout(&ctx, &display.layout);
                self.display_scene(&ctx, display, rect.width())
            }
        };
        self.painter.paint(&canvas, &scene);
        match &state {
            State::Intro { denied, .. } => {
                if *denied {
                    explain_denial(ui, rect);
                }
            }
            State::Display(display) => {
                let response = ui.interact(rect, ui.scope_id().with("display"), Sense::click());
                response.context_menu(|ui| self.menu(ui, display.slot));
                self.scroll(&ctx);
            }
        }
        self.fit_height(&ctx, rect.size(), scene.height);
    }
}

fn elevator_command() -> String {
    const NAME: &str = "stardisplay-elevator";
    let beside = std::env::current_exe().ok().map(|path| path.with_file_name(NAME)).filter(|path| path.is_file());
    let source = beside.map_or(NAME.to_owned(), |path| path.display().to_string());
    format!("sudo install -m755 '{source}' /usr/local/bin/ && sudo setcap cap_sys_ptrace=ep /usr/local/bin/{NAME}")
}

fn explain_denial(ui: &mut Ui, rect: egui::Rect) {
    let area = egui::Rect::from_min_max(rect.lerp_inside(vec2(0.05, 0.69)), rect.max - vec2(10.0, 5.0));
    let text = |text: &str| RichText::new(text).font(FontId::monospace(11.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.colored_label(
            Color32::from_rgb(255, 160, 122),
            text("Linux does not let Star Display read the emulator. Install its elevator once, in a terminal:"),
        );
        let command = elevator_command();
        ui.label(text(&command));
        if ui.button(text("Copy")).clicked() {
            ui.ctx().copy_text(command);
        }
    });
}

#[derive(Debug, Default)]
struct HeightRequest {
    width: f32,
    width_changed: f64,
    requested: Option<f32>,
}

#[derive(Debug, PartialEq)]
enum Fit {
    Done,
    Wait(f32),
    Request(f32),
}

impl HeightRequest {
    fn next(&mut self, width: f32, height: f32, now: f64) -> Fit {
        if self.width != width {
            (self.width, self.width_changed) = (width, now);
        }
        if self.requested == Some(height) {
            return Fit::Done;
        }
        let rest = self.width_changed + RESIZE_PAUSE - now;
        if self.requested.is_some() && rest > 0.0 {
            return Fit::Wait(rest as f32);
        }
        self.requested = Some(height);
        Fit::Request(height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_is_requested_once() {
        let mut request = HeightRequest::default();
        assert_eq!(request.next(360.0, 470.0, 0.0), Fit::Request(470.0));
        assert_eq!(request.next(360.0, 470.0, 5.0), Fit::Done);
        assert_eq!(request.next(360.0, 300.0, 6.0), Fit::Request(300.0));
    }

    #[test]
    fn the_height_waits_until_the_user_stops_resizing() {
        let mut request = HeightRequest::default();
        request.next(360.0, 470.0, 0.0);
        assert!(matches!(request.next(400.0, 520.0, 1.0), Fit::Wait(_)));
        assert!(matches!(request.next(420.0, 545.0, 1.1), Fit::Wait(_)));
        assert_eq!(request.next(420.0, 545.0, 1.4), Fit::Request(545.0));
    }
}
