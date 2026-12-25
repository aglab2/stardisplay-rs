use stardisplay_core::locate;
use stardisplay_core::memory::N64Memory;
use stardisplay_core::rom::Rom;
use stardisplay_core::scene::Intro;
use stardisplay_emulator::{Console, OpenError};
use tokio::sync::watch;

use crate::layouts::Layouts;
use crate::session::{Notices, Session, State, publish};

const ROM_SIZES_MB: [usize; 7] = [64, 48, 32, 24, 16, 8, 1];
const CHECKSUM_WORD: usize = 4;

pub fn attach(layouts: &Layouts, notices: &Notices, states: &watch::Sender<State>) -> Option<Session<Console>> {
    let mut intro = Intro::default();
    let Some(process) = stardisplay_emulator::find() else {
        publish(states, intro.into());
        return None;
    };
    intro.emulator = true;
    let project64 = process.is_project64();
    let console = match Console::open(process) {
        Ok(console) => console,
        Err(error) => {
            publish(states, State::Intro { intro, denied: matches!(error, OpenError::Denied(_)) });
            return None;
        }
    };
    intro.hack = true;
    publish(states, intro.into());

    let mut ram = vec![0; locate::SCAN_WORDS];
    console.read_ram(0, &mut ram).ok()?;
    let location = locate::locate(&ram)?;
    let words = read_rom(&console)?;
    let checksum = words[CHECKSUM_WORD] as u16;
    let rom = Rom::new(words.iter().flat_map(|word| word.to_be_bytes()).collect());
    let layout = layouts.load(&rom.name()).unwrap_or_else(|error| {
        notices.send_replace(error);
        layouts.load_downloaded(&rom.name())
    });
    intro.ready = true;
    publish(states, intro.into());
    Some(Session::new(console, location, rom, checksum, layout).in_project64(project64))
}

fn read_rom(memory: &impl N64Memory) -> Option<Vec<u32>> {
    ROM_SIZES_MB.into_iter().find_map(|mb| {
        let mut words = vec![0; (mb << 20) / 4];
        memory.read_rom(0, &mut words).ok().map(|()| words)
    })
}
