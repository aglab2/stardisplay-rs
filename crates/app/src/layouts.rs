use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use stardisplay_core::layout::Layout;

fn path(folder: &Path, rom_name: &str) -> Option<PathBuf> {
    let forbidden = |c: char| c.is_control() || "/\\:".contains(c);
    let usable = !rom_name.is_empty() && !rom_name.contains(forbidden);
    usable.then(|| folder.join(format!("{rom_name}.jsml")))
}

pub fn load(folder: &Path, rom_name: &str) -> Layout {
    let Some(path) = path(folder, rom_name) else { return Layout::default() };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                eprintln!("{}: {error}", path.display());
            }
            return Layout::default();
        }
    };
    Layout::parse(&text).unwrap_or_else(|error| {
        eprintln!("{}: {error}", path.display());
        Layout::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rom_name_cannot_leave_the_folder() {
        let folder = Path::new("/data/layouts");
        for name in ["", "../secret", "/etc/passwd", "..\\secret", "C:secret", "a/b", "a\0b"] {
            assert_eq!(path(folder, name), None, "{name:?}");
        }
        for name in ["..", "SM64 King Bob-omb", "MARIO'S TURN!"] {
            assert_eq!(path(folder, name).unwrap().parent(), Some(folder), "{name:?}");
        }
    }

    #[test]
    fn a_missing_layout_is_the_default_one() {
        assert_eq!(load(Path::new("/nonexistent"), "ASA"), Layout::default());
    }
}
