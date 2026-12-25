use std::io;

use stardisplay_core::memory::{N64Memory, ReadError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Process {}

impl Process {
    pub fn is_project64(&self) -> bool {
        match *self {}
    }
}

pub fn find() -> Option<Process> {
    None
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the system does not allow reading the emulator's memory ({0})")]
    Denied(io::Error),
    #[error("no console memory found in the emulator")]
    NotFound,
}

pub enum Console {}

impl Console {
    pub fn open(process: Process) -> Result<Self, OpenError> {
        match process {}
    }
}

impl N64Memory for Console {
    fn read_ram(&self, _: u32, _: &mut [u32]) -> Result<(), ReadError> {
        match *self {}
    }

    fn read_rom(&self, _: u32, _: &mut [u32]) -> Result<(), ReadError> {
        match *self {}
    }
}
