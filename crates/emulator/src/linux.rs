use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use stardisplay_elevator::relay::{self, Relay};
use stardisplay_elevator::{self as elevator, Emulator};

use crate::scan::{MIN_REGION, Region, join};
use crate::{OpenError, Project64};

const ELEVATOR_DIR: &str = "/usr/local/bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub emulator: Emulator,
}

impl Process {
    pub fn project64(&self) -> Option<Project64> {
        let native = || {
            let executable = fs::read_link(format!("/proc/{}/exe", self.pid)).ok()?;
            Some(executable.file_name()?.to_str()?.to_ascii_lowercase().starts_with("project64"))
        };
        (self.emulator == Emulator::Project64)
            .then(|| if native() == Some(true) { Project64::Linux } else { Project64::Windows })
    }

    pub(crate) fn open(self) -> Result<(Memory, Vec<(u64, u64)>), OpenError> {
        let memory = open_memory(self.pid)?;
        Ok((memory, regions(&fs::read_to_string(format!("/proc/{}/maps", self.pid))?)))
    }
}

pub fn find() -> Option<Process> {
    let entries = fs::read_dir("/proc").ok()?.flatten();
    let pids = entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok());
    let emulators = pids.filter_map(|pid| Some(Process { pid, emulator: elevator::emulator_at(pid)? }));
    emulators.min_by_key(|process| (process.emulator, process.pid))
}

pub(crate) enum Memory {
    File(File),
    Relay(Relay),
}

impl Memory {
    pub fn read_exact_at(&self, out: &mut [u8], addr: u64) -> io::Result<()> {
        match self {
            Self::File(file) => file.read_exact_at(out, addr),
            Self::Relay(relay) => relay.read_exact_at(out, addr),
        }
    }

    pub fn write_all_at(&self, data: &[u8], addr: u64) -> io::Result<()> {
        match self {
            Self::File(file) => file.write_all_at(data, addr),
            Self::Relay(_) => Err(io::ErrorKind::PermissionDenied.into()),
        }
    }

    pub fn can_write(&self) -> bool {
        matches!(self, Self::File(_))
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
    let mut owners = Vec::new();
    let mut parse = |line| {
        let mut fields = str::split_whitespace(line);
        let (start, end) = fields.next()?.split_once('-')?;
        let access = fields.next()?;
        let path = fields.nth(3).unwrap_or_default();
        let (start, end) = (u64::from_str_radix(start, 16).ok()?, u64::from_str_radix(end, 16).ok()?);
        let shared = ["/memfd:", "/dev/shm/"].iter().any(|prefix| path.starts_with(prefix));
        let device = path.starts_with("/dev/") && !shared;
        // The ROM of Project64 is read-only, files on the disk never matter
        let usable = access.starts_with("rw") && !device || access.starts_with("r-") && (shared || path.is_empty());
        let owner = owners.iter().position(|known| *known == path).unwrap_or(owners.len());
        if owner == owners.len() {
            owners.push(path);
        }
        usable.then_some(Region { start, end, owner: owner as u64 })
    };
    join(maps.lines().filter_map(&mut parse), MIN_REGION)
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
20000000-20001000 rwxs 00000000 00:01 6365                /memfd:wine-mapping (deleted)
20001000-20800000 r-xs 00001000 00:01 6365                /memfd:wine-mapping (deleted)
30000000-34000000 r--p 00000000 103:04 77                 /games/hack.z64
7f1180a1d000-7f1180a58000 rw-p 0081c000 103:04 6291918    /cores/parallel_n64_next_libretro.so
";
        assert_eq!(
            regions(maps),
            [(0x7f11_80a5_8000, 0x7f11_8f28_c000), (0x248_0000, 0x2c8_0000), (0x2000_0000, 0x2080_0000)]
        );
    }
}
