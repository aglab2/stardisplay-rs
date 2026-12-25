#![windows_subsystem = "windows"]

mod attach;
mod layouts;
mod painter;
mod session;
mod window;

use std::time::Duration;

use directories::ProjectDirs;
use eframe::egui::ViewportBuilder;
use stardisplay_core::scene::Intro;
use tokio::runtime;
use tokio::sync::{mpsc, watch};

use crate::layouts::Layouts;
use crate::window::{DEFAULT_SIZE, Window};

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(1);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folders = ProjectDirs::from("", "", "stardisplay").ok_or("the home folder is unknown")?;
    let layouts = Layouts::new(folders.data_dir());
    let runtime = runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    let (command_sender, commands) = mpsc::unbounded_channel();
    let (state_sender, states) = watch::channel(Intro::default().into());

    let source = layouts.clone();
    let download = move |rom_name| source.clone().download(rom_name);
    runtime.spawn(session::run(move |states: &_| attach::attach(&layouts, states), download, commands, state_sender));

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
            let (ctx, mut changes) = (cc.egui_ctx.clone(), states.clone());
            handle.spawn(async move {
                while changes.changed().await.is_ok() {
                    ctx.request_repaint();
                }
            });
            Ok(Box::new(Window::new(&cc.egui_ctx, states, command_sender)))
        }),
    );
    runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);
    Ok(result?)
}
