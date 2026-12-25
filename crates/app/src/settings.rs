use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use skrifa::{FontRef, MetadataProvider};
use stardisplay_core::icon::Icon;
use stardisplay_core::scene::Options;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub display: Options,
    pub background: Extra,
    pub font: Extra,
    pub skipped_version: String,
    pub fit_layouts: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    pub enabled: bool,
    pub path: PathBuf,
}

impl Extra {
    pub fn file(&self) -> Option<&Path> {
        self.enabled.then_some(self.path.as_path())
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    eprintln!("{}: {error}", path.display());
                }
                return Self::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|error| {
            eprintln!("{}: {error}", path.display());
            Self::default()
        })
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let unfinished = path.with_extension(format!("{}.part", std::process::id()));
        fs::write(&unfinished, serde_json::to_string_pretty(self)?)?;
        fs::rename(unfinished, path)
    }
}

pub fn read_background(path: &Path) -> Result<Icon, String> {
    let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Icon::decode(&data).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn read_font(path: &Path) -> Result<Vec<u8>, String> {
    let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let usable = FontRef::new(&data).is_ok_and(|font| font.charmap().map('V').is_some());
    if usable { Ok(data) } else { Err(format!("{} is not a usable font", path.display())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart_and_damage_means_defaults() {
        let folder = std::env::temp_dir().join(format!("stardisplay-settings-test-{}", std::process::id()));
        let path = folder.join("sub/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let mut settings = Settings::default();
        settings.display.max_rows = 12;
        settings.background = Extra { enabled: true, path: "/a.png".into() };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        fs::write(&path, r#"{"display":{"max_rows":5},"unknown":1}"#).unwrap();
        assert_eq!(Settings::load(&path).display, Options { max_rows: 5, ..Options::default() });
        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn broken_fonts_and_backgrounds_are_refused() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        assert!(read_font(&assets.join("LiberationMono-Regular.ttf")).is_ok());
        assert!(read_font(&assets.join("red.png")).is_err());
        assert!(read_background(&assets.join("red.png")).is_ok());
        assert!(read_background(&assets.join("LiberationMono-Regular.ttf")).is_err());
        assert!(read_background(Path::new("/nonexistent")).is_err());
    }
}
