use crate::layout::{Layout, StarData};
use crate::locate::SaveLocation;
use crate::memory::{N64Memory, ReadError, WriteError, ram_bytes, ram_u32};
use crate::save::{Merge, SaveFile};

const STAR_COUNT: u32 = 0x33_b21a;
const HEALTH: u32 = 0x33_b21e;
const PLAY_MODE: u32 = 0x33_b238;
const WARP_DESTINATION: u32 = 0x33_b248;
const HUD_KEYS: u32 = 0x33_b268;

const FULL_HEALTH: u16 = 0x0880;
const CHANGE_LEVEL: u16 = 4;
const START_WARP: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error(transparent)]
    Read(#[from] ReadError),
    #[error(transparent)]
    Write(#[from] WriteError),
    #[error("this hack has no such file")]
    NoSuchFile,
    #[error("No cheating on decomp ROMs allowed FUNgineer")]
    Decomp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveEdit {
    ToggleStars(StarData),
    ToggleFlags([u8; 3]),
    Complete,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Warp {
    pub level: u8,
    pub area: u8,
    pub node: u8,
}

fn write_u16(mem: &impl N64Memory, addr: u32, value: u16) -> Result<(), EditError> {
    let shift = if addr & 2 == 0 { 16 } else { 0 };
    let word = ram_u32(mem, addr & !3)? & !(0xffff << shift) | (value as u32) << shift;
    Ok(mem.write_ram(addr & !3, &[word])?)
}

impl SaveLocation {
    fn file(&self, slot: u8) -> Result<(u32, u32), EditError> {
        let size = self.copy_size * 2;
        let offset = size * slot as u32;
        if offset + size > self.buffer_size {
            return Err(EditError::NoSuchFile);
        }
        Ok((self.buffer + offset, size))
    }

    pub fn edit(&self, mem: &impl N64Memory, slot: u8, edit: SaveEdit, layout: &Layout) -> Result<(), EditError> {
        self.change(mem, slot, layout, |save| match edit {
            SaveEdit::ToggleStars(stars) => save.toggle(stars.offset, stars.mask),
            SaveEdit::ToggleFlags(bits) => save.toggle_flags(bits),
            SaveEdit::Complete => save.complete(layout),
            SaveEdit::Clear => *save = SaveFile::empty(save.bytes().len()),
        })?;
        Ok(())
    }

    pub fn merge(
        &self,
        mem: &impl N64Memory,
        slot: u8,
        received: &[u8],
        layout: &Layout,
    ) -> Result<(SaveFile, Merge), EditError> {
        self.change(mem, slot, layout, |save| save.merge(received))
    }

    fn change<T>(
        &self,
        mem: &impl N64Memory,
        slot: u8,
        layout: &Layout,
        change: impl FnOnce(&mut SaveFile) -> T,
    ) -> Result<(SaveFile, T), EditError> {
        let (addr, size) = self.file(slot)?;
        let old = SaveFile::new(ram_bytes(mem, addr, size as usize)?);
        let mut new = old.clone();
        let result = change(&mut new);
        if !self.is_decomp() {
            write_u16(mem, STAR_COUNT, new.star_count(layout) as u16)?;
        }
        let words = old.bytes().as_chunks::<4>().0.iter().zip(new.bytes().as_chunks().0);
        for (addr, (old, new)) in (addr..).step_by(4).zip(words) {
            if old != new {
                mem.write_ram(addr, &[u32::from_be_bytes(*new)])?;
            }
        }
        Ok((new, result))
    }

    pub fn clear(&self, mem: &impl N64Memory, slot: u8) -> Result<(), EditError> {
        let (addr, size) = self.file(slot)?;
        Ok(mem.write_ram(addr, &vec![0; size as usize / 4])?)
    }

    pub fn warp(&self, mem: &impl N64Memory, warp: Warp) -> Result<(), EditError> {
        if self.is_decomp() {
            return Err(EditError::Decomp);
        }
        write_u16(mem, HEALTH, FULL_HEALTH)?;
        write_u16(mem, HUD_KEYS, 0)?;
        let destination = u32::from_be_bytes([START_WARP, warp.level, warp.area, warp.node]);
        mem.write_ram(WARP_DESTINATION, &[destination])?;
        write_u16(mem, PLAY_MODE, CHANGE_LEVEL)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    struct Ram(RefCell<Vec<u32>>);

    impl Ram {
        fn new() -> Self {
            Self(RefCell::new(vec![0x1111_1111; 0x20_0000]))
        }

        fn changes(&self) -> Vec<(u32, u32)> {
            let ram = self.0.borrow();
            (0..).step_by(4).zip(ram.iter().copied()).filter(|(_, word)| *word != 0x1111_1111).collect()
        }
    }

    impl N64Memory for Ram {
        fn read_ram(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
            let at = addr as usize / 4;
            out.copy_from_slice(&self.0.borrow()[at..at + out.len()]);
            Ok(())
        }

        fn read_rom(&self, addr: u32, _: &mut [u32]) -> Result<(), ReadError> {
            Err(ReadError { addr })
        }

        fn write_ram(&self, addr: u32, words: &[u32]) -> Result<(), WriteError> {
            let at = addr as usize / 4;
            self.0.borrow_mut()[at..at + words.len()].copy_from_slice(words);
            Ok(())
        }
    }

    fn location(buffer: u32) -> SaveLocation {
        SaveLocation { buffer, buffer_size: 0x200, copy_size: 0x38, code_addr: 0, code: Vec::new() }
    }

    const VANILLA: u32 = 0x20_7700;
    const STAR: SaveEdit = SaveEdit::ToggleStars(StarData { offset: 0x0d, mask: 0b110 });

    #[test]
    fn only_the_words_that_change_are_written() {
        let ram = Ram::new();
        let layout = Layout::default();
        location(VANILLA).edit(&ram, 1, STAR, &layout).unwrap();
        let mut save = SaveFile::new(vec![0x11; 0x70]);
        save.toggle(0x0d, 0b110);
        let count = 0x1111_0000 | save.star_count(&layout);
        assert_eq!(ram.changes(), [(VANILLA + 0x70 + 0x0c, 0x1117_1111), (0x33_b218, count)]);
    }

    #[test]
    fn decomp_hacks_have_no_known_star_count_and_no_warps() {
        let ram = Ram::new();
        let location = location(0x4_b4a0);
        location.edit(&ram, 0, STAR, &Layout::default()).unwrap();
        assert_eq!(ram.changes(), [(0x4_b4ac, 0x1117_1111)]);
        assert_eq!(location.warp(&ram, Warp { level: 9, area: 1, node: 10 }), Err(EditError::Decomp));
    }

    #[test]
    fn nothing_is_written_outside_the_save_buffer() {
        let ram = Ram::new();
        let location = SaveLocation { buffer_size: 0xe0, ..location(VANILLA) };
        assert_eq!(location.edit(&ram, 2, STAR, &Layout::default()), Err(EditError::NoSuchFile));
        assert_eq!(location.clear(&ram, 3), Err(EditError::NoSuchFile));
        assert_eq!(ram.changes(), []);
    }

    #[test]
    fn clearing_leaves_the_other_files_alone() {
        let ram = Ram::new();
        location(VANILLA).clear(&ram, 1).unwrap();
        let cleared: Vec<_> = (VANILLA + 0x70..VANILLA + 0xe0).step_by(4).map(|addr| (addr, 0)).collect();
        assert_eq!(ram.changes(), cleared);
    }
}
