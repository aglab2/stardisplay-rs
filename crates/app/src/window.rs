use std::path::PathBuf;

use eframe::egui::{
    self, Color32, Context, DragValue, Event, FontId, MouseWheelUnit, RichText, Sense, TextEdit, Ui, Vec2,
    ViewportCommand, vec2,
};
use stardisplay_core::edit::{SaveEdit, Warp};
use stardisplay_core::layout::{Arrangement, Icons, Layout, Line, Side};
use stardisplay_core::levels;
use stardisplay_core::scene::{self, Input, Scene};
use tokio::sync::{oneshot, watch};

use crate::dialogs::{
    FlagsEditor, LineEditor, Recolor, UpdateAnswer, WarpWindow, ask, ask_update, child_window, sync_window,
};
use crate::files::Files;
use crate::painter::{self, Painter};
use crate::session::{Command, Display, State, Target};
use crate::settings::{self, Extra, Settings};
use crate::sync::Address;
use crate::update::{self, Release};

pub const DEFAULT_SIZE: Vec2 = vec2(360.0, 460.0);
const DEFAULT_STARS_SHOWN: u8 = 7;
const MENU_HEIGHT: f32 = 260.0;
const RESIZE_PAUSE: f64 = 0.2;
const POINTS_PER_ROW: f32 = 23.0;
const READ_ONLY: &str = "Install stardisplay-elevator to edit the game.";
const NO_CHEATING: &str = "No cheating on decomp ROMs allowed FUNgineer";
const ONE_ARRANGEMENT: &str = "Only Parallel Launcher layouts can be arranged in both ways.";
const FILES: [&str; 4] = ["File A", "File B", "File C", "File D"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Watch,
    EditLayout,
    EditFile,
    ClickToWarp,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picking {
    Background,
    Font,
}

pub struct Window {
    states: watch::Receiver<State>,
    notices: watch::Receiver<String>,
    files: Files,
    painter: Painter,
    settings: Settings,
    settings_path: PathBuf,
    applied: (Option<PathBuf>, Option<PathBuf>),
    picking: Option<(Picking, oneshot::Receiver<PathBuf>)>,
    show_settings: bool,
    mode: Mode,
    line_editor: Option<LineEditor>,
    recolor: Option<Recolor>,
    update: Option<Release>,
    found_update: Option<oneshot::Receiver<Release>>,
    asks_overwrite: bool,
    asks_complete: Option<Target>,
    flags_editor: Option<FlagsEditor>,
    warp_window: Option<WarpWindow>,
    warp: Warp,
    show_sync: bool,
    show_others: bool,
    address: Address,
    notice: Option<String>,
    size: SizeRequest,
    scrolled: f32,
}

impl Window {
    pub fn new(
        ctx: &Context,
        states: watch::Receiver<State>,
        notices: watch::Receiver<String>,
        files: Files,
        settings_path: PathBuf,
    ) -> Self {
        painter::install_fonts(ctx, None);
        ctx.set_theme(egui::Theme::Dark);
        let settings = Settings::load(&settings_path);
        files.send(Command::SetMaxRows(settings.display.max_rows));
        files.send(Command::SetFitting(settings.fit_layouts));
        let mut window = Self {
            states,
            notices,
            files,
            painter: Painter::new(ctx),
            settings,
            settings_path,
            applied: (None, None),
            picking: None,
            show_settings: false,
            mode: Mode::default(),
            line_editor: None,
            recolor: None,
            update: None,
            found_update: None,
            asks_overwrite: false,
            asks_complete: None,
            flags_editor: None,
            warp_window: None,
            warp: Warp { level: 0, area: 1, node: 10 },
            show_sync: false,
            show_others: false,
            address: Address::default(),
            notice: None,
            size: SizeRequest::default(),
            scrolled: 0.0,
        };
        let before = window.settings.clone();
        window.apply_files(ctx);
        window.save_settings(&before);
        window.look_for_update(ctx);
        window
    }

    fn look_for_update(&mut self, ctx: &Context) {
        let (sender, receiver) = oneshot::channel();
        self.found_update = Some(receiver);
        let (ctx, skipped) = (ctx.clone(), self.settings.skipped_version.clone());
        self.files.runtime.spawn(async move {
            if let Some(release) = update::check(skipped).await {
                let _ = sender.send(release);
                ctx.request_repaint();
            }
        });
    }

    fn offer_update(&mut self, ctx: &Context) {
        if let Some(Ok(release)) = self.found_update.as_mut().map(oneshot::Receiver::try_recv) {
            (self.update, self.found_update) = (Some(release), None);
        }
        let Some(release) = &self.update else { return };
        match ask_update(ctx, release) {
            None => return,
            Some(UpdateAnswer::NotNow) => {}
            Some(UpdateAnswer::Skip) => self.settings.skipped_version = release.version.clone(),
            Some(UpdateAnswer::Update) => {
                let (ctx, release, notices) = (ctx.clone(), release.clone(), self.files.notices.clone());
                self.files.runtime.spawn(async move {
                    let page = release.page.clone();
                    match update::install(release).await {
                        Ok(()) => ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, ViewportCommand::Close),
                        Err(error) => {
                            notices.send_replace(format!("The update failed: {error}\nYou can get it from {page}"));
                        }
                    }
                });
            }
        }
        self.update = None;
    }

    fn apply_files(&mut self, ctx: &Context) {
        let wanted = self.settings.background.file().map(Into::into);
        if self.applied.0 != wanted {
            let image = wanted.as_deref().map(settings::read_background).transpose().unwrap_or_else(|error| {
                self.settings.background.enabled = false;
                self.notice = Some(error);
                None
            });
            self.painter.set_background(ctx, image.as_ref());
            self.applied.0 = image.and(wanted);
        }
        let wanted = self.settings.font.file().map(Into::into);
        if self.applied.1 != wanted {
            let font = wanted.as_deref().map(settings::read_font).transpose().unwrap_or_else(|error| {
                self.settings.font.enabled = false;
                self.notice = Some(error);
                None
            });
            self.applied.1 = font.is_some().then_some(wanted).flatten();
            painter::install_fonts(ctx, font);
        }
    }

    fn display_scene(&self, ctx: &Context, display: &Display, width: f32) -> Scene {
        scene::build(&Input {
            layout: &display.layout,
            save: &display.save,
            others: self.show_others.then_some(&display.others),
            collectables: display.collectables,
            level: display.level,
            last_star: &display.last_star,
            first_row: display.first_row,
            options: &self.settings.display,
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
                    MouseWheelUnit::Page => delta.y * self.settings.display.max_rows as f32,
                };
            }
        }
        let rows = self.scrolled.trunc();
        if rows != 0.0 {
            self.scrolled -= rows;
            self.files.send(Command::Scroll(rows as i32));
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.files.send(Command::SetEditing(mode == Mode::EditLayout));
    }

    fn menu(&mut self, ui: &mut Ui, display: &Display) {
        let ctx = ui.ctx().clone();
        let mut chosen = false;
        let mut item = |ui: &mut Ui, enabled: bool, text: &str| {
            let clicked = ui.add_enabled(enabled, egui::Button::new(text)).clicked();
            chosen |= clicked;
            clicked
        };
        ui.menu_button("Layout", |ui| {
            if item(ui, true, "Load") {
                self.files.send(Command::LoadLayout);
            }
            if item(ui, true, "Load Default") {
                self.files.send(Command::LoadDefaultLayout);
            }
            if item(ui, true, "Load From...") {
                self.files.open_layout();
            }
            if item(ui, true, "Save") {
                self.asks_overwrite = self.files.layouts.own_path(&display.layout_of).is_some_and(|path| path.exists());
                if !self.asks_overwrite {
                    self.files.send(Command::SaveLayout);
                }
            }
            if item(ui, true, "Save As...") {
                self.files.save_layout_as(&display.layout_of);
            }
            ui.separator();
            ui.add_enabled_ui(display.from_parallel_launcher, |ui| {
                for (fit, name) in [(false, "Parallel Launcher arrangement"), (true, "Fit to Star Display")] {
                    if ui.radio(self.settings.fit_layouts == fit, name).clicked() {
                        self.settings.fit_layouts = fit;
                        ui.close();
                    }
                }
            })
            .response
            .on_disabled_hover_text(ONE_ARRANGEMENT);
        });
        let editing = self.mode == Mode::EditLayout;
        if item(ui, true, if editing { "Stop Editing Layout" } else { "Edit Layout" }) {
            self.set_mode(if editing { Mode::Watch } else { Mode::EditLayout });
        }
        if item(ui, true, "Settings...") {
            self.show_settings = true;
        }
        ui.menu_button("Game Edits", |ui| {
            let can_write = display.can_write;
            if !can_write {
                let notice = RichText::new("Read-only").strong().color(Color32::from_rgb(255, 190, 80));
                ui.label(notice).on_hover_text(READ_ONLY);
                ui.separator();
            }
            for (mode, name) in [(Mode::EditFile, "Edit File"), (Mode::ClickToWarp, "Click to Warp")] {
                let on = self.mode == mode;
                if ui.add_enabled(can_write, egui::Button::selectable(on, name)).clicked() {
                    if mode == Mode::ClickToWarp && display.decomp {
                        self.notice = Some(NO_CHEATING.to_owned());
                    } else {
                        self.set_mode(if on { Mode::Watch } else { mode });
                    }
                    ui.close();
                }
            }
            if item(ui, can_write, "Warp to level...") {
                if display.decomp {
                    self.notice = Some(NO_CHEATING.to_owned());
                } else {
                    let level = display.level.unwrap_or_default();
                    self.warp_window = Some(WarpWindow { warp: Warp { level, area: 1, node: 10 } });
                }
            }
            if item(ui, can_write, "Edit Flags...") {
                self.flags_editor = Some(FlagsEditor::new(display));
            }
            if item(ui, can_write, "100% File") {
                self.asks_complete = Some(display.target);
            }
            if item(ui, true, "Save File to .eep...") {
                self.files.export_save(display);
            }
            let on = display.delete_on_reset && !display.decomp;
            let delete = egui::Button::selectable(on, "Delete file on reset");
            if ui.add_enabled(can_write && !display.decomp, delete).clicked() {
                self.files.send(Command::SetDeleteOnReset(!on));
                ui.close();
            }
            ui.menu_button("Pick File", |ui| {
                for (index, name) in (0..).zip(FILES) {
                    if ui.radio(index == display.target.slot, name).clicked() {
                        self.files.send(Command::PickFile(index));
                        ui.close();
                    }
                }
            });
        });
        ui.menu_button("Icons", |ui| {
            if item(ui, !display.decomp, "Import from RAM") {
                self.files.send(Command::IconsFromGame);
            }
            if item(ui, !display.decomp, "Import from z64...") {
                self.files.icons_from_rom();
            }
            if item(ui, true, "Import from image...") {
                self.files.icons_from_image();
            }
            if item(ui, true, "Import extra star from image...") {
                self.files.extra_star_from_image();
            }
            if item(ui, true, "Saturate") {
                self.edit_icons(Icons::saturated);
            }
            if item(ui, true, "Recolor...") {
                self.recolor = Some(Recolor::new(&ctx, &display.layout));
            }
            if item(ui, true, "Switch empty stars") {
                self.edit_icons(|icons| icons.with_hollow(!icons.hollow));
            }
        });
        ui.menu_button("Advanced", |ui| {
            if item(ui, !display.decomp, "Import Star Masks...") {
                self.files.import_star_masks();
            }
            if item(ui, true, "Reset Highlight") {
                self.files.send(Command::ResetHighlight);
            }
        });
        if item(ui, display.can_write, "Sync Online...") {
            self.show_sync = true;
        }
        ui.menu_button("Sync Lockout", |ui| {
            if ui.add(egui::Button::selectable(self.show_others, "Show other player stars")).clicked() {
                self.show_others = !self.show_others;
                ui.close();
            }
            if item(ui, true, "Clear other player stars") {
                self.files.send(Command::ForgetOthers);
            }
        });
        if display.decomp {
            ui.weak("Decomp hack: its ROM cannot be read");
        }
        if chosen {
            ui.close();
        }
    }

    fn edit_icons(&self, change: impl FnOnce(&Icons) -> Icons + Send + 'static) {
        self.files.edit(move |layout: &mut Layout| {
            layout.icons = change(&layout.icons);
            Ok(())
        });
    }

    fn click(&mut self, ctx: &Context, display: &Display, at: Vec2, width: f32) {
        let window = scene::Window { first_row: display.first_row, rows: self.settings.display.max_rows };
        if self.settings.display.only_collectables {
            return;
        }
        let Some(hit) = scene::hit(&display.layout, window, painter::font_metrics(ctx), width, at.x, at.y) else {
            return;
        };
        match self.mode {
            Mode::Watch => {}
            Mode::EditFile => {
                let Some(Line::Course(course)) = display.layout.line(hit.side, hit.row) else { return };
                for stars in display.layout.clicked(&course, hit.star) {
                    let edit = SaveEdit::ToggleStars(stars);
                    self.files.send(Command::EditSave { target: display.target, edit });
                }
            }
            Mode::ClickToWarp => {
                let below = (hit.row..).map_while(|row| display.layout.line(hit.side, row));
                let course =
                    below.filter_map(|line| if let Line::Course(course) = line { Some(course) } else { None }).next();
                let level = course.and_then(|course| levels::by_save_offset(course.stars()?.offset));
                if let Some(level) = level {
                    let warp = Warp { level: level.id, ..self.warp };
                    self.files.send(Command::Warp { target: display.target, warp });
                }
            }
            Mode::EditLayout if display.layout.arrangement == Arrangement::ParallelLauncher => {}
            Mode::EditLayout => match (display.layout.line(hit.side, hit.row), hit.star) {
                (Some(Line::Course(_)), Some(star)) => self.toggle_star(hit.side, hit.row, star),
                _ => self.line_editor = LineEditor::new(&display.layout, hit.side, hit.row),
            },
        }
    }

    fn toggle_star(&self, side: Side, row: usize, star: u8) {
        self.files.edit(move |layout| {
            layout.toggle_star(side, row, star);
            Ok(())
        });
    }

    fn dialogs(&mut self, ctx: &Context, state: &State) {
        if self.notices.has_changed().unwrap_or(false) {
            self.notice = Some(self.notices.borrow_and_update().clone());
        }
        if self.line_editor.as_mut().is_some_and(|editor| editor.show(ctx, &self.files)) {
            self.line_editor = None;
        }
        if self.flags_editor.as_mut().is_some_and(|editor| editor.show(ctx, &self.files)) {
            self.flags_editor = None;
        }
        if self.recolor.as_mut().is_some_and(|recolor| recolor.show(ctx, &self.files)) {
            self.recolor = None;
        }
        self.offer_update(ctx);
        if self.show_sync {
            let paused = match state {
                State::Display(display) => display.sharing_paused.as_deref(),
                State::Intro { .. } => None,
            };
            self.show_sync = !sync_window(ctx, &mut self.address, &self.files, paused);
        }
        if self.show_settings {
            self.settings_window(ctx);
        }
        if let State::Display(display) = state {
            if let Some(window) = &mut self.warp_window
                && let Some(go) = window.show(ctx)
            {
                if go {
                    self.warp = window.warp;
                    self.files.send(Command::Warp { target: display.target, warp: self.warp });
                }
                self.warp_window = None;
            }
            if let Some(target) = self.asks_complete {
                let question =
                    format!("Give {} all stars, keys and caps?", FILES[target.slot as usize].replace("File", "file"));
                let answer = ask(ctx, "100% File", &question, ["OK", "Cancel"]);
                if answer == Some(0) {
                    self.files.send(Command::EditSave { target, edit: SaveEdit::Complete });
                }
                if answer.is_some() {
                    self.asks_complete = None;
                }
            }
            if self.asks_overwrite {
                let question =
                    format!("There already is a layout for {}. Do you want to overwrite it?", display.layout_of);
                let answer = ask(ctx, "Save Layout", &question, ["Overwrite", "Save As...", "Cancel"]);
                match answer {
                    Some(0) => self.files.send(Command::SaveLayout),
                    Some(1) => self.files.save_layout_as(&display.layout_of),
                    _ => {}
                }
                self.asks_overwrite = answer.is_none();
            }
            if display.other_hack_waits {
                let question =
                    format!("Another hack is running, but the layout of {} has unsaved changes.", display.layout_of);
                match ask(ctx, "Unsaved Layout", &question, ["Save", "Discard"]) {
                    Some(0) => self.files.send(Command::LeaveLayout { save: true }),
                    Some(1) => self.files.send(Command::LeaveLayout { save: false }),
                    _ => {}
                }
            }
        }
        if let Some(notice) = &self.notice
            && ask(ctx, "Star Display", notice, ["OK"]).is_some()
        {
            self.notice = None;
        }
    }

    fn settings_window(&mut self, ctx: &Context) {
        if let Some((picking, receiver)) = &mut self.picking {
            match receiver.try_recv() {
                Ok(path) => {
                    let extra = Extra { enabled: true, path };
                    match picking {
                        Picking::Background => self.settings.background = extra,
                        Picking::Font => self.settings.font = extra,
                    }
                    self.picking = None;
                }
                Err(oneshot::error::TryRecvError::Closed) => self.picking = None,
                Err(oneshot::error::TryRecvError::Empty) => ctx.request_repaint_after_secs(0.1),
            }
        }
        let before = self.settings.clone();
        let mut wanted = None;
        let closed = child_window(ctx, "settings", "Settings", vec2(360.0, 370.0), |ui| {
            let display = &mut self.settings.display;
            ui.checkbox(&mut display.show_collectables, "Show collectables");
            ui.checkbox(&mut display.compact_collectables, "Draw collectables minimized");
            ui.checkbox(&mut display.only_collectables, "Show only collectables");
            ui.checkbox(&mut display.show_last_star, "Highlight last collected star");
            ui.checkbox(&mut display.highlight_labels, "Highlight text for collected items");
            ui.checkbox(&mut display.show_star_count, "Show collected stars line");
            ui.checkbox(&mut display.show_caption, "Show text line after display");
            ui.add_enabled(display.show_caption, TextEdit::singleline(&mut display.caption));
            ui.horizontal(|ui| {
                ui.label("Drawn rows limit");
                ui.add(DragValue::new(&mut display.max_rows).range(1..=1000));
            });
            ui.separator();
            for (picking, name, extra) in [
                (Picking::Background, "Use custom background", &mut self.settings.background),
                (Picking::Font, "Use custom font", &mut self.settings.font),
            ] {
                let chosen = !extra.path.as_os_str().is_empty();
                ui.add_enabled(chosen, egui::Checkbox::new(&mut extra.enabled, name));
                ui.horizontal(|ui| {
                    if ui.button("Browse...").clicked() {
                        wanted = Some(picking);
                    }
                    ui.weak(extra.path.file_name().map(|name| name.to_string_lossy()).unwrap_or_default());
                });
            }
            ui.separator();
            if ui.button("Load Default").clicked() {
                let skipped_version = std::mem::take(&mut self.settings.skipped_version);
                self.settings = Settings { skipped_version, ..Settings::default() };
            }
        });
        if let Some(picking) = wanted {
            let receiver = match picking {
                Picking::Background => self.files.browse("Images", &["png", "jpg", "jpeg", "bmp", "gif", "svg"]),
                Picking::Font => self.files.browse("Fonts", &["ttf", "otf"]),
            };
            self.picking = Some((picking, receiver));
        }
        self.apply_files(ctx);
        if self.settings.display.max_rows != before.display.max_rows {
            self.files.send(Command::SetMaxRows(self.settings.display.max_rows));
        }
        self.show_settings = !closed;
        if self.settings != before {
            ctx.request_repaint();
        }
    }

    fn save_settings(&mut self, before: &Settings) {
        if self.settings != *before
            && let Err(error) = self.settings.save(&self.settings_path)
        {
            self.notice = Some(format!("The settings cannot be saved: {error}"));
        }
        if self.settings.fit_layouts != before.fit_layouts {
            self.files.send(Command::SetFitting(self.settings.fit_layouts));
        }
    }

    fn fit(&mut self, ctx: &Context, size: Vec2, height: f32, stars_shown: Option<u8>) {
        let now = ctx.input(|input| input.time);
        match self.size.next(size.x, height.ceil(), stars_shown, now) {
            Fit::Done => {}
            Fit::Wait(seconds) => ctx.request_repaint_after_secs(seconds),
            Fit::Request(width, height) => ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(width, height))),
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let before = self.settings.clone();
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
        let mut stars_shown = None;
        let mut height = scene.height;
        match &state {
            State::Intro { denied, .. } => {
                if *denied {
                    explain_denial(ui, rect);
                }
            }
            State::Display(display) => {
                stars_shown = Some(display.layout.stars_shown);
                let response = ui.interact(rect, ui.scope_id().with("display"), Sense::click());
                if response.clicked()
                    && let Some(at) = response.interact_pointer_pos()
                {
                    self.click(&ctx, display, at - rect.min, rect.width());
                }
                response.context_menu(|ui| self.menu(ui, display));
                if response.context_menu_opened() {
                    height = height.max(MENU_HEIGHT);
                }
                self.scroll(&ctx);
            }
        }
        self.dialogs(&ctx, &state);
        self.save_settings(&before);
        self.fit(&ctx, rect.size(), height, stars_shown);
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
    let why = if cfg!(windows) {
        "Windows does not let Star Display read the emulator. Start both the same way: with or without administrator rights."
    } else {
        "Linux does not let Star Display read the emulator. Install its elevator once, in a terminal:"
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.colored_label(Color32::from_rgb(255, 160, 122), text(why));
        if cfg!(windows) {
            return;
        }
        let command = elevator_command();
        ui.label(text(&command));
        if ui.button(text("Copy")).clicked() {
            ui.ctx().copy_text(command);
        }
    });
}

#[derive(Debug, Default)]
struct SizeRequest {
    width: f32,
    width_changed: f64,
    requested: Option<f32>,
    stars_shown: Option<u8>,
}

#[derive(Debug, PartialEq)]
enum Fit {
    Done,
    Wait(f32),
    Request(f32, f32),
}

impl SizeRequest {
    fn next(&mut self, width: f32, height: f32, stars_shown: Option<u8>, now: f64) -> Fit {
        if self.width != width {
            (self.width, self.width_changed) = (width, now);
        }
        if let Some(stars_shown) = stars_shown {
            let before = self.stars_shown.replace(stars_shown).unwrap_or(DEFAULT_STARS_SHOWN);
            if before != stars_shown {
                self.requested = None;
                return Fit::Request((width * stars_shown as f32 / before as f32).round(), height);
            }
        }
        if self.requested == Some(height) {
            return Fit::Done;
        }
        let rest = self.width_changed + RESIZE_PAUSE - now;
        if self.requested.is_some() && rest > 0.0 {
            return Fit::Wait(rest as f32);
        }
        self.requested = Some(height);
        Fit::Request(width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_is_requested_once() {
        let mut request = SizeRequest::default();
        assert_eq!(request.next(360.0, 470.0, None, 0.0), Fit::Request(360.0, 470.0));
        assert_eq!(request.next(360.0, 470.0, Some(7), 5.0), Fit::Done);
        assert_eq!(request.next(360.0, 300.0, Some(7), 6.0), Fit::Request(360.0, 300.0));
    }

    #[test]
    fn the_height_waits_until_the_user_stops_resizing() {
        let mut request = SizeRequest::default();
        request.next(360.0, 470.0, None, 0.0);
        assert!(matches!(request.next(400.0, 520.0, None, 1.0), Fit::Wait(_)));
        assert!(matches!(request.next(420.0, 545.0, None, 1.1), Fit::Wait(_)));
        assert_eq!(request.next(420.0, 545.0, None, 1.4), Fit::Request(420.0, 545.0));
    }

    #[test]
    fn stars_keep_their_size_when_a_layout_shows_more() {
        let mut request = SizeRequest::default();
        request.next(350.0, 470.0, Some(7), 0.0);
        assert_eq!(request.next(350.0, 412.0, Some(8), 1.0), Fit::Request(400.0, 412.0));
        assert_eq!(request.next(400.0, 470.0, Some(8), 2.0), Fit::Request(400.0, 470.0));
        assert_eq!(request.next(400.0, 470.0, Some(8), 3.0), Fit::Done);
    }
}
