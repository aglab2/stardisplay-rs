#![windows_subsystem = "windows"]

mod attach;
mod dialogs;
mod files;
mod layouts;
mod painter;
mod session;
mod settings;
mod sync;
mod update;
mod web;
mod window;

use std::time::Duration;

use directories::ProjectDirs;
use eframe::egui::ViewportBuilder;
use stardisplay_core::scene::Intro;
use tokio::runtime;
use tokio::sync::{mpsc, watch};

use crate::files::Files;
use crate::layouts::Layouts;
use crate::session::Desk;
use crate::sync::Status;
use crate::window::{DEFAULT_SIZE, Window};

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(1);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folders = ProjectDirs::from("", "", "stardisplay").ok_or("the home folder is unknown")?;
    update::remove_old_version();
    let layouts = Layouts::new(folders.data_dir());
    let runtime = runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    let settings_path = folders.config_dir().join("settings.json");
    let (command_sender, commands) = mpsc::unbounded_channel();
    let (state_sender, states) = watch::channel(Intro::default().into());
    let (notice_sender, notices) = watch::channel(String::new());
    let (room_sender, room) = watch::channel(Status::default());
    let files = Files {
        runtime: runtime.handle().clone(),
        commands: command_sender,
        notices: notice_sender.clone(),
        layouts: layouts.clone(),
        room: room_sender,
    };

    let desk = Desk::new(layouts.clone(), notice_sender.clone());
    let source = layouts.clone();
    let download = move |rom_name| source.clone().download(rom_name);
    let attach = move |states: &_| attach::attach(&layouts, &notice_sender, states);
    runtime.spawn(session::run(attach, download, desk, commands, state_sender));

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("stardisplay")
            .with_inner_size(DEFAULT_SIZE)
            .with_min_inner_size([120.0, 60.0]),
        ..Default::default()
    };
    let handle = runtime.handle().clone();
    let result = eframe::run_native(
        "Star Display",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let (mut changes, mut told, mut room) = (states.clone(), notices.clone(), room.clone());
            handle.spawn(async move {
                while tokio::select! {
                    changed = changes.changed() => changed.is_ok(),
                    changed = told.changed() => changed.is_ok(),
                    changed = room.changed() => changed.is_ok(),
                } {
                    ctx.request_repaint();
                }
            });
            Ok(Box::new(Window::new(&cc.egui_ctx, states, notices, files, settings_path)))
        }),
    );
    runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);
    Ok(result?)
}
