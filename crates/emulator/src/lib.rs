#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", test))]
mod scan;

#[cfg(target_os = "linux")]
pub use linux::{Console, OpenError, Process, find};
