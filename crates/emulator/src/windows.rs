use std::ffi::c_void;
use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_READONLY,
    PAGE_READWRITE, PAGE_WRITECOPY, VirtualQueryEx,
};
use windows_sys::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, HIGH_PRIORITY_CLASS, OpenProcess, PROCESS_QUERY_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, QueryFullProcessImageNameW,
    SetPriorityClass,
};

use crate::scan::{MIN_REGION, Region, join};
use crate::{OpenError, Project64};

const PROGRAMS: [&str; 6] = ["project64.exe", "project64d.exe", "mupen64.exe", "retroarch.exe", "rmg.exe", "ares.exe"];
const RIGHTS: u32 =
    PROCESS_QUERY_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
const LONGEST_PATH: usize = 0x8000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    program: usize,
}

fn program(file_name: &[u16]) -> Option<usize> {
    let name = String::from_utf16_lossy(file_name).to_ascii_lowercase();
    PROGRAMS.iter().position(|program| *program == name)
}

pub fn find() -> Option<Process> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } != 0;
    let mut found: Vec<Process> = Vec::new();
    while more {
        let name = entry.szExeFile.split(|&unit| unit == 0).next().unwrap_or_default();
        found.extend(program(name).map(|program| Process { pid: entry.th32ProcessID, program }));
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } != 0;
    }
    found.into_iter().min_by_key(|process| (process.program, process.pid))
}

impl Process {
    pub fn project64(&self) -> Option<Project64> {
        (self.program < 2).then_some(Project64::Windows)
    }

    pub(crate) fn open(self) -> Result<(Memory, Vec<(u64, u64)>), OpenError> {
        let handle = unsafe { OpenProcess(RIGHTS, 0, self.pid) };
        if handle.is_null() {
            let error = io::Error::last_os_error();
            let denied = error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32);
            return Err(if denied { OpenError::Denied(error) } else { error.into() });
        }
        let memory = Memory(unsafe { OwnedHandle::from_raw_handle(handle) });
        // The number may have been reused since the search, the handle keeps it from now on
        if memory.program() != Some(self.program) {
            return Err(OpenError::NotFound);
        }
        unsafe {
            SetPriorityClass(memory.handle(), HIGH_PRIORITY_CLASS);
            SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        }
        let regions = memory.regions();
        Ok((memory, regions))
    }
}

pub(crate) struct Memory(OwnedHandle);

fn checked(succeeded: i32, done: usize, wanted: usize) -> io::Result<()> {
    if succeeded == 0 {
        return Err(io::Error::last_os_error());
    }
    if done == wanted { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}

impl Memory {
    fn handle(&self) -> *mut c_void {
        self.0.as_raw_handle()
    }

    fn program(&self) -> Option<usize> {
        let mut path = vec![0; LONGEST_PATH];
        let mut len = path.len() as u32;
        let known = unsafe { QueryFullProcessImageNameW(self.handle(), 0, path.as_mut_ptr(), &mut len) };
        let path = path.get(..len as usize).filter(|_| known != 0)?;
        program(path.rsplit(|&unit| unit == b'\\' as u16).next()?)
    }

    fn regions(&self) -> Vec<(u64, u64)> {
        let mut regions = Vec::new();
        let mut addr = 0;
        loop {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let size = size_of::<MEMORY_BASIC_INFORMATION>();
            if unsafe { VirtualQueryEx(self.handle(), addr as *const c_void, &mut info, size) } == 0 {
                return join(regions, MIN_REGION);
            }
            let start = info.BaseAddress as u64;
            let end = start + info.RegionSize as u64;
            let usable = matches!(
                info.Protect,
                PAGE_READONLY | PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
            );
            if info.State == MEM_COMMIT && info.Protect & PAGE_GUARD == 0 && usable {
                regions.push(Region { start, end, owner: info.AllocationBase as u64 });
            }
            if end <= addr {
                return join(regions, MIN_REGION);
            }
            addr = end;
        }
    }

    pub fn read_exact_at(&self, out: &mut [u8], addr: u64) -> io::Result<()> {
        let mut done = 0;
        let (from, to) = (addr as *const c_void, out.as_mut_ptr().cast());
        let succeeded = unsafe { ReadProcessMemory(self.handle(), from, to, out.len(), &mut done) };
        checked(succeeded, done, out.len())
    }

    pub fn write_all_at(&self, data: &[u8], addr: u64) -> io::Result<()> {
        let mut done = 0;
        let (to, from) = (addr as *mut c_void, data.as_ptr().cast());
        let succeeded = unsafe { WriteProcessMemory(self.handle(), to, from, data.len(), &mut done) };
        checked(succeeded, done, data.len())
    }

    pub fn can_write(&self) -> bool {
        true
    }
}
