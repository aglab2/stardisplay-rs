use std::fs;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use rfd::AsyncFileDialog;
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Icons, Layout};
use stardisplay_core::rom::Rom;
use stardisplay_core::save::SaveFile;
use stardisplay_emulator::Project64;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::spawn_blocking;

use crate::layouts::Layouts;
use crate::session::{Command, Display, Notices};
use crate::sync::{Address, Room, Status};

const LAYOUTS: (&str, &[&str]) = ("Layouts", &["jsml", "json", "txt"]);
const ROMS: (&str, &[&str]) = ("ROM files", &["z64", "n64", "v64"]);
const IMAGES: (&str, &[&str]) = ("Images", &["png", "jpg", "jpeg", "gif", "bmp", "svg"]);

#[derive(Clone)]
pub struct Files {
    pub runtime: Handle,
    pub commands: mpsc::UnboundedSender<Command>,
    pub notices: Notices,
    pub layouts: Layouts,
    pub room: watch::Sender<Status>,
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

// The emulator may have the file open, so it is changed in place
fn write_eeprom(path: &Path, save: &SaveFile, slot: u8) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
    let mut eeprom = Vec::new();
    file.read_to_end(&mut eeprom)?;
    file.rewind()?;
    file.write_all(&save.export(slot, eeprom))
}

fn luna_folders(project64: Project64) -> Vec<PathBuf> {
    let roaming = if project64 == Project64::Linux {
        std::env::home_dir().map(|home| home.join(".dows")).into_iter().collect()
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).into_iter().collect()
    } else {
        let home = std::env::home_dir().map(|home| home.join(".wine"));
        let prefix = std::env::var_os("WINEPREFIX").map(PathBuf::from).or(home);
        let users = prefix.and_then(|prefix| fs::read_dir(prefix.join("drive_c/users")).ok());
        users.into_iter().flatten().flatten().map(|user| user.path().join("AppData/Roaming")).collect::<Vec<_>>()
    };
    roaming.into_iter().map(|folder| folder.join("Luna-Project64/Save")).filter(|folder| folder.is_dir()).collect()
}

impl Files {
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn join(&self, address: Address) {
        self.send(Command::Join(Room::join(&self.runtime, address, self.room.clone())));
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

    pub fn export_save(&self, display: &Display) {
        let (save, slot) = (display.save.clone(), display.target.slot);
        let name = format!("{}.eep", display.rom_name);
        let folders = display.project64.map(luna_folders).unwrap_or_default();
        let letter = (b'A' + slot) as char;
        let known = folders.iter().map(|folder| folder.join(&name)).find(|path| path.is_file());
        let mut dialog = AsyncFileDialog::new()
            .set_title(format!("Save file {letter} into .eep"))
            .add_filter("EEPROM save", &["eep"])
            .add_filter("All files", &["*"])
            .set_file_name(name);
        if let Some(folder) = folders.first() {
            dialog = dialog.set_directory(folder);
        }
        let notices = self.notices.clone();
        self.runtime.spawn(async move {
            let path = match known {
                Some(path) => path,
                None => match dialog.save_file().await {
                    Some(file) => file.path().to_owned(),
                    None => return,
                },
            };
            let written = spawn_blocking(move || match write_eeprom(&path, &save, slot) {
                Ok(()) => format!("File {letter} saved to {}", path.display()),
                Err(error) => format!("Can't save .eep: {error}"),
            });
            if let Ok(message) = written.await {
                notices.send_replace(message);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_are_exported_into_new_and_existing_files() {
        let path = std::env::temp_dir().join(format!("stardisplay-eeprom-test-{}", std::process::id()));
        let _ = fs::remove_file(&path);
        let save = SaveFile::new(vec![1; 0x70]);
        write_eeprom(&path, &save, 0).unwrap();
        assert_eq!(fs::read(&path).unwrap(), save.export(0, Vec::new()));
        fs::write(&path, [9; 0x800]).unwrap();
        write_eeprom(&path, &save, 3).unwrap();
        assert_eq!(fs::read(&path).unwrap(), save.export(3, vec![9; 0x800]));
        fs::remove_file(path).unwrap();
    }
}
