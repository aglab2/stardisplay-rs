#![cfg(target_os = "linux")]

pub mod relay;

use std::fs::File;
use std::io::{self, IoSlice, IoSliceMut, Read};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::process::{Command, Stdio};

use rustix::fs::{AtFlags, CWD, Mode, OFlags, openat, readlinkat, statat};
use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer, SendAncillaryMessage,
    SendFlags, SocketFlags, SocketType, recvmsg, sendmsg, socketpair,
};

pub const PROGRAM: &str = "stardisplay-elevator";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Emulator {
    Project64,
    Mupen64,
    RetroArch,
    Rmg,
    Ares,
}

pub fn identify(executable: &str, process_name: &str) -> Option<Emulator> {
    match process_name.to_ascii_lowercase().as_str() {
        "project64.exe" | "project64d.exe" => return Some(Emulator::Project64),
        "mupen64.exe" => return Some(Emulator::Mupen64),
        "retroarch.exe" => return Some(Emulator::RetroArch),
        "rmg.exe" => return Some(Emulator::Rmg),
        "ares.exe" => return Some(Emulator::Ares),
        _ => {}
    }
    match executable.to_ascii_lowercase().as_str() {
        "project64" => Some(Emulator::Project64),
        "mupen64plus" | "mupen64plus-gui" | "simple64-gui" => Some(Emulator::Mupen64),
        "retroarch" => Some(Emulator::RetroArch),
        "rmg" => Some(Emulator::Rmg),
        "ares" => Some(Emulator::Ares),
        _ => None,
    }
}

fn open_process(pid: u32) -> io::Result<OwnedFd> {
    Ok(openat(CWD, format!("/proc/{pid}"), OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())?)
}

fn identify_process(process: impl AsFd) -> io::Result<Option<Emulator>> {
    let executable = readlinkat(&process, "exe", Vec::new())?.into_string().map_err(io::Error::other)?;
    let mut name = String::new();
    File::from(openat(&process, "comm", OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?).read_to_string(&mut name)?;
    let executable = executable.trim_end_matches(" (deleted)");
    let file_name = Path::new(executable).file_name().and_then(|name| name.to_str()).unwrap_or_default();
    Ok(identify(file_name, name.trim_end()))
}

pub fn emulator_at(pid: u32) -> Option<Emulator> {
    identify_process(open_process(pid).ok()?).ok()?
}

pub fn open_emulator_memory(pid: u32) -> io::Result<OwnedFd> {
    let process = open_process(pid)?;
    // The order matters. Checking first would let the process pass and then turn into a
    // privileged program before its memory is opened.
    let memory = openat(&process, "mem", OFlags::RDWR | OFlags::CLOEXEC, Mode::empty())?;
    let refuse = |why| Err(io::Error::new(io::ErrorKind::PermissionDenied, why));
    if statat(&process, "status", AtFlags::empty())?.st_uid != rustix::process::getuid().as_raw() {
        return refuse("not a process of this user");
    }
    if identify_process(&process)?.is_none() {
        return refuse("not a known emulator");
    }
    Ok(memory)
}

pub fn send_file(socket: impl AsFd, file: impl AsFd) -> io::Result<()> {
    let files = [file.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    control.push(SendAncillaryMessage::ScmRights(&files));
    sendmsg(socket, &[IoSlice::new(&[0])], &mut control, SendFlags::NOSIGNAL)?;
    Ok(())
}

fn receive_file(socket: impl AsFd) -> io::Result<Option<OwnedFd>> {
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let mut byte = [0];
    recvmsg(socket, &mut [IoSliceMut::new(&mut byte)], &mut control, RecvFlags::CMSG_CLOEXEC)?;
    Ok(control.drain().find_map(|message| match message {
        RecvAncillaryMessage::ScmRights(mut files) => files.next(),
        _ => None,
    }))
}

pub fn request(elevator: &Path, pid: u32) -> io::Result<OwnedFd> {
    let (ours, theirs) = socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None)?;
    let mut command = Command::new(elevator);
    command.arg(pid.to_string()).stdin(theirs).stdout(Stdio::null()).stderr(Stdio::piped());
    let child = command.spawn()?;
    drop(command);
    let file = receive_file(&ours);
    let output = child.wait_with_output()?;
    file?.ok_or_else(|| {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        io::Error::new(io::ErrorKind::PermissionDenied, format!("{PROGRAM}: {reason}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_emulators() {
        assert_eq!(identify("retroarch", "AppRun"), Some(Emulator::RetroArch));
        assert_eq!(identify("RetroArch-Linux-x86_64.AppImage", "RetroArch-Linux"), None);
        assert_eq!(identify("wine64-preloader", "Project64.exe"), Some(Emulator::Project64));
        assert_eq!(identify("Project64", "Project64"), Some(Emulator::Project64));
        assert_eq!(identify("wine64-preloader", "explorer.exe"), None);
    }

    #[test]
    fn emulators_are_preferred_in_the_order_of_the_original() {
        use Emulator::*;
        assert!([Project64, Mupen64, RetroArch, Rmg, Ares].is_sorted());
    }

    #[test]
    fn refuses_other_programs() {
        let error = open_emulator_memory(std::process::id()).unwrap_err();
        assert_eq!(error.to_string(), "not a known emulator");
        assert!(open_emulator_memory(1).is_err());
    }

    #[test]
    fn files_survive_the_trip() {
        let (a, b) = socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None).unwrap();
        send_file(&a, File::open("/proc/self/comm").unwrap()).unwrap();
        let mut text = String::new();
        File::from(receive_file(&b).unwrap().unwrap()).read_to_string(&mut text).unwrap();
        assert!(!text.is_empty());
        drop(a);
        assert!(receive_file(&b).unwrap().is_none());
    }
}
