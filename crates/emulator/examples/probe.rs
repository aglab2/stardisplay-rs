#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use stardisplay_core::memory::N64Memory;
    use stardisplay_core::snapshot::{Collectables, Snapshot};
    use stardisplay_core::{layout::Layout, locate, rom::Rom};
    use std::time::Instant;

    let process = stardisplay_emulator::find().ok_or("no emulator is running")?;
    println!("{process:?}");
    let start = Instant::now();
    let console = stardisplay_emulator::Console::open(process)?;
    println!("RAM at {:#x}, ROM at {:#x}, found in {:?}", console.ram, console.rom, start.elapsed());

    let mut ram = vec![0; locate::SCAN_WORDS];
    console.read_ram(0, &mut ram)?;
    let location = locate::locate(&ram).ok_or("no save data found")?;
    println!(
        "save data at {:#x}, copies of {:#x} bytes, decomp: {}",
        location.buffer,
        location.copy_size,
        location.is_decomp()
    );

    let size = [64, 48, 32, 24, 16, 8].into_iter().map(|mb| mb << 20);
    let data = size
        .map(|size| vec![0u32; size / 4])
        .find_map(|mut words| console.read_rom(0, &mut words).ok().map(|()| words));
    let bytes: Vec<u8> = data.ok_or("the ROM is unreadable")?.iter().flat_map(|word| word.to_be_bytes()).collect();
    if let Some(path) = std::env::args().nth(1) {
        let file = std::fs::read(path)?;
        let len = file.len().min(bytes.len());
        println!("{} of {len} bytes differ from the ROM file", (0..len).filter(|&i| file[i] != bytes[i]).count());
    }
    let rom = Rom::new(bytes);
    println!("hack: {:?}", rom.name());

    let start = Instant::now();
    let snapshot = Snapshot::capture(&console, &location, Some(&rom), 0)?.ok_or("the game is still starting")?;
    println!("snapshot took {:?}", start.elapsed());
    println!("file A has {} stars by the default layout", snapshot.save.star_count(&Layout::default()));
    if let Some(play) = snapshot.play {
        println!("{play:?}");
        println!("{:?}", Collectables::new(&play, rom.totals(play.level, play.area, play.selected_star)));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {}
