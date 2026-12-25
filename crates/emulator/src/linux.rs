use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use stardisplay_core::memory::{N64Memory, ReadError, WriteError};
use stardisplay_elevator::relay::{self, Relay};
use stardisplay_elevator::{self as elevator, Emulator};

use crate::scan::scan;

const ELEVATOR_DIR: &str = "/usr/local/bin";
const MIN_REGION: u64 = 0x40_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub emulator: Emulator,
}

impl Process {
    pub fn is_project64(&self) -> bool {
        self.emulator == Emulator::Project64
    }
}

pub fn find() -> Option<Process> {
    let entries = fs::read_dir("/proc").ok()?.flatten();
    let pids = entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok());
    let emulators = pids.filter_map(|pid| Some(Process { pid, emulator: elevator::emulator_at(pid)? }));
    emulators.min_by_key(|process| (process.emulator, process.pid))
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("Linux does not allow reading the emulator's memory ({0})")]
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
        let memory = open_memory(process.pid)?;
        let regions = regions(&fs::read_to_string(format!("/proc/{}/maps", process.pid))?);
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
        let Memory::File(file) = &self.memory else { return Err(WriteError { addr }) };
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        file.write_all_at(&bytes, self.ram + addr as u64).map_err(|_| WriteError { addr })
    }

    fn can_write(&self) -> bool {
        matches!(self.memory, Memory::File(_))
    }
}

enum Memory {
    File(File),
    Relay(Relay),
}

impl Memory {
    fn read_exact_at(&self, out: &mut [u8], addr: u64) -> io::Result<()> {
        match self {
            Self::File(file) => file.read_exact_at(out, addr),
            Self::Relay(relay) => relay.read_exact_at(out, addr),
        }
    }
}

fn open_memory(pid: u32) -> Result<Memory, OpenError> {
    let mut denied = match OpenOptions::new().read(true).write(true).open(format!("/proc/{pid}/mem")) {
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => error,
        result => return Ok(Memory::File(result?)),
    };
    if let Some(program) = elevator_path() {
        match elevator::request(&program, pid) {
            Ok(memory) => return Ok(Memory::File(memory.into())),
            Err(error) => denied = error,
        }
    }
    let relay = Path::new(relay::PATH);
    if relay.is_file() {
        return Ok(Memory::Relay(Relay::start(relay, pid)?));
    }
    Err(OpenError::Denied(denied))
}

fn elevator_path() -> Option<PathBuf> {
    let ours = std::env::current_exe().ok();
    let dirs = [Some(Path::new(ELEVATOR_DIR)), ours.as_deref().and_then(Path::parent)];
    dirs.into_iter().flatten().map(|dir| dir.join(elevator::PROGRAM)).find(|path| path.is_file())
}

fn regions(maps: &str) -> Vec<(u64, u64)> {
    let parse = |line: &str| {
        let mut fields = line.split_whitespace();
        let (start, end) = fields.next()?.split_once('-')?;
        let access = fields.next()?;
        let path = fields.nth(3).unwrap_or_default();
        let (start, end) = (u64::from_str_radix(start, 16).ok()?, u64::from_str_radix(end, 16).ok()?);
        let device = path.starts_with("/dev/") && !path.starts_with("/dev/shm/");
        (access.starts_with("rw") && !device && end - start >= MIN_REGION).then_some((start, end))
    };
    maps.lines().filter_map(parse).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_regions_that_can_hold_ram() {
        let maps = "\
7f1180746000-7f11809f7000 r--p 00546000 103:04 6291918    /cores/parallel_n64_next_libretro.so
7f1180a58000-7f118f28c000 rw-p 00000000 00:00 0
7f1108000000-7f110c000000 rw-s 00000000 00:05 1055        /dev/nvidia0
02480000-02c80000 rwxs 00000000 00:01 6365                /memfd:wine-mapping (deleted)
7f10f4021000-7f10f8000000 ---p 00000000 00:00 0
7f1180a1d000-7f1180a58000 rw-p 0081c000 103:04 6291918    /cores/parallel_n64_next_libretro.so
";
        assert_eq!(regions(maps), [(0x7f11_80a5_8000, 0x7f11_8f28_c000), (0x248_0000, 0x2c8_0000)]);
    }
}
