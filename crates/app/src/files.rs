use std::fs;
use std::path::PathBuf;

use rfd::AsyncFileDialog;
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Icons, Layout};
use stardisplay_core::rom::Rom;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::spawn_blocking;

use crate::layouts::Layouts;
use crate::session::{Command, Notices};

const LAYOUTS: (&str, &[&str]) = ("Layouts", &["jsml", "json", "txt"]);
const ROMS: (&str, &[&str]) = ("ROM files", &["z64", "n64", "v64"]);
const IMAGES: (&str, &[&str]) = ("Images", &["png", "jpg", "jpeg", "gif", "bmp", "svg"]);

#[derive(Clone)]
pub struct Files {
    pub runtime: Handle,
    pub commands: mpsc::UnboundedSender<Command>,
    pub notices: Notices,
    pub layouts: Layouts,
}

fn dialog((name, extensions): (&str, &[&str])) -> AsyncFileDialog {
    AsyncFileDialog::new().add_filter(name, extensions).add_filter("All files", &["*"])
}

fn read_icon(path: PathBuf) -> Result<Icon, String> {
    let data = fs::read(&path).map_err(|error| format!("{} cannot be read: {error}", path.display()))?;
    Icon::decode(&data).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_rom(path: PathBuf) -> Result<Rom, String> {
    fs::read(&path).map(Rom::new).map_err(|error| format!("{} cannot be read: {error}", path.display()))
}

impl Files {
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn edit(&self, edit: impl FnOnce(&mut Layout) -> Result<(), String> + Send + 'static) {
        self.send(Command::Edit(Box::new(edit)));
    }

    fn pick(&self, dialog: AsyncFileDialog, command: impl FnOnce(PathBuf) -> Result<Command, String> + Send + 'static) {
        let files = self.clone();
        self.runtime.spawn(async move {
            let Some(file) = dialog.pick_file().await else { return };
            let path = file.path().to_owned();
            match spawn_blocking(move || command(path)).await {
                Ok(Ok(command)) => files.send(command),
                Ok(Err(error)) => _ = files.notices.send_replace(error),
                Err(_) => {}
            }
        });
    }

    pub fn open_layout(&self) {
        let folder = self.layouts.own_folder();
        let start = if folder.is_dir() { dialog(LAYOUTS).set_directory(folder) } else { dialog(LAYOUTS) };
        self.pick(start, |path| Ok(Command::OpenLayout(path)));
    }

    pub fn save_layout_as(&self, name: &str) {
        let folder = self.layouts.own_folder();
        let _ = fs::create_dir_all(folder);
        let name = self.layouts.own_path(name).and_then(|path| Some(path.file_name()?.to_str()?.to_owned()));
        let dialog = AsyncFileDialog::new()
            .add_filter("Star Display layout", &["jsml"])
            .set_directory(folder)
            .set_file_name(name.unwrap_or_else(|| "layout.jsml".to_owned()));
        let files = self.clone();
        self.runtime.spawn(async move {
            if let Some(file) = dialog.save_file().await {
                files.send(Command::SaveLayoutAs(file.path().to_owned()));
            }
        });
    }

    pub fn import_star_masks(&self) {
        self.pick(dialog(ROMS), |path| {
            let rom = read_rom(path)?;
            Ok(Command::Edit(Box::new(move |layout| {
                rom.import_star_masks(layout).map_err(|error| format!("Failed to import star masks: {error}"))
            })))
        });
    }

    pub fn icons_from_rom(&self) {
        self.pick(dialog(ROMS), |path| {
            let icon = read_rom(path)?.star_icon().map_err(|error| format!("Failed to import star icons: {error}"))?;
            Ok(Command::Edit(Box::new(move |layout| {
                layout.icons = Icons::replaced(&icon);
                Ok(())
            })))
        });
    }

    pub fn icons_from_image(&self) {
        self.pick(dialog(IMAGES), |path| {
            let icon = read_icon(path)?;
            Ok(Command::Edit(Box::new(move |layout| {
                layout.icons = Icons::replaced(&icon);
                Ok(())
            })))
        });
    }

    pub fn extra_star_from_image(&self) {
        self.pick(dialog(IMAGES), |path| {
            let icon = read_icon(path)?;
            Ok(Command::Edit(Box::new(move |layout| {
                layout.icons = layout.icons.with_extra(&icon);
                Ok(())
            })))
        });
    }

    pub fn browse(&self, name: &'static str, extensions: &'static [&'static str]) -> oneshot::Receiver<PathBuf> {
        let (sender, receiver) = oneshot::channel();
        self.runtime.spawn(async move {
            if let Some(file) = dialog((name, extensions)).pick_file().await {
                let _ = sender.send(file.path().to_owned());
            }
        });
        receiver
    }
}
