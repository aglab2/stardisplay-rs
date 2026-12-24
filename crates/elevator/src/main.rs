#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    let result = std::env::args()
        .nth(1)
        .and_then(|pid| pid.parse().ok())
        .ok_or_else(|| std::io::Error::other("expected a process number"))
        .and_then(stardisplay_elevator::open_emulator_memory)
        .and_then(|memory| stardisplay_elevator::send_file(std::io::stdin(), memory));
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
