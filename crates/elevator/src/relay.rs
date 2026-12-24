use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use rustix::io::Errno;
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType, recv, send, socketpair};

pub const PATH: &str = "/usr/local/bin/linux_elevator";

const MAX_READ: usize = 0x1_0000;
const REPLY_HEADER: usize = 8;

pub struct Relay {
    pid: u32,
    socket: Mutex<Option<OwnedFd>>,
    child: Child,
}

impl Relay {
    pub fn start(program: &Path, pid: u32) -> io::Result<Self> {
        let (ours, theirs) = socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None)?;
        let child = Command::new(program).arg("0").stdin(theirs).stdout(Stdio::null()).spawn()?;
        Ok(Self { pid, socket: Mutex::new(Some(ours)), child })
    }

    pub fn read_exact_at(&self, out: &mut [u8], addr: u64) -> io::Result<()> {
        let guard = self.socket.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let socket = guard.as_ref().expect("only taken when dropped");
        let mut reply = vec![0; REPLY_HEADER + out.len().min(MAX_READ)];
        for (index, chunk) in out.chunks_mut(MAX_READ).enumerate() {
            let request = request(self.pid, chunk.len(), addr + (index * MAX_READ) as u64);
            retry(|| send(socket, &request, SendFlags::NOSIGNAL))?;
            let reply = &mut reply[..REPLY_HEADER + chunk.len()];
            let received = retry(|| recv(socket, &mut *reply, RecvFlags::empty()).map(|(_, len)| len))?;
            let read = i32::from_ne_bytes([reply[4], reply[5], reply[6], reply[7]]);
            if received != reply.len() || read != chunk.len() as i32 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            chunk.copy_from_slice(&reply[REPLY_HEADER..]);
        }
        Ok(())
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        *self.socket.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        let _ = self.child.wait();
    }
}

fn request(pid: u32, size: usize, addr: u64) -> [u8; 16] {
    let mut request = [0; 16];
    request[..4].copy_from_slice(&pid.to_ne_bytes());
    request[4..8].copy_from_slice(&(size as u32).to_ne_bytes());
    request[8..].copy_from_slice(&addr.to_ne_bytes());
    request
}

fn retry<T>(mut call: impl FnMut() -> Result<T, Errno>) -> io::Result<T> {
    loop {
        match call() {
            Err(Errno::INTR) => {}
            result => return Ok(result?),
        }
    }
}
