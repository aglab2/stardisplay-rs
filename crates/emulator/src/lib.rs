#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", test))]
mod scan;
#[cfg(not(target_os = "linux"))]
mod unsupported;

#[cfg(target_os = "linux")]
pub use linux::{Console, OpenError, Process, find};
#[cfg(not(target_os = "linux"))]
pub use unsupported::{Console, OpenError, Process, find};
