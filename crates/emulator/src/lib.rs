#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

mod scan;

use std::io;

use stardisplay_core::memory::{N64Memory, ReadError, WriteError};

use crate::scan::scan;
use crate::system::Memory;
pub use crate::system::{Process, find};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Project64 {
    Windows,
    Linux,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the system does not allow reading the emulator's memory ({0})")]
    Denied(io::Error),
    #[error("the emulator could not be accessed: {0}")]
    Io(#[from] io::Error),
    #[error("no console memory found in the emulator")]
    NotFound,
}

pub struct Console {
    memory: Memory,
    pub ram: u64,
    pub rom: u64,
}

impl Console {
    pub fn open(process: Process) -> Result<Self, OpenError> {
        let (memory, regions) = process.open()?;
        let found = scan(&regions, |addr, out| memory.read_exact_at(out, addr).is_ok());
        let (Some(ram), Some(rom)) = (found.ram, found.rom) else { return Err(OpenError::NotFound) };
        Ok(Self { memory, ram, rom })
    }

    fn read(&self, base: u64, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
        let mut bytes = vec![0; out.len() * 4];
        self.memory.read_exact_at(&mut bytes, base + addr as u64).map_err(|_| ReadError { addr })?;
        for (word, bytes) in out.iter_mut().zip(bytes.as_chunks().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        Ok(())
    }
}

impl N64Memory for Console {
    fn read_ram(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
        self.read(self.ram, addr, out)
    }

    fn read_rom(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
        self.read(self.rom, addr, out)
    }

    fn write_ram(&self, addr: u32, words: &[u32]) -> Result<(), WriteError> {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.memory.write_all_at(&bytes, self.ram + addr as u64).map_err(|_| WriteError { addr })
    }

    fn can_write(&self) -> bool {
        self.memory.can_write()
    }
}
