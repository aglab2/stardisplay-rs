use crate::locate::SaveLocation;
use crate::memory::{N64Memory, ReadError, ram_bytes, ram_u8, ram_u32};
use crate::rom::{Behaviours, Rom, Totals};
use crate::save::SaveFile;

const GLOBAL_TIMER: u32 = 0x32_d580;
const CURRENT_LEVEL: u32 = 0x32_ddf9;
const CURRENT_AREA: u32 = 0x33_b24a;
const RED_COINS: u32 = 0x36_13fe;
const SELECTED_STAR: u32 = 0x1a_81a0;
const SEGMENT_13_ADDR: u32 = 0x33_b400 + 4 * 0x13;
const STAR_TEXTURE: u32 = 0x06_4f80 + 0x4800;
const ROM_CHECKSUM: u32 = 0x10;

const BOOT_FRAMES: i32 = 30;

const OBJECT_LIST: u32 = 0x33_d488;
const MAX_OBJECTS: usize = 300;

const DEFAULT_SECRET: u32 = 0x3f1c;
const DEFAULT_PANEL: u32 = 0x05d8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error(transparent)]
    Read(#[from] ReadError),
    #[error("a different hack has been loaded")]
    HackChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub save: SaveFile,
    pub rom_checksum: u16,
    pub play: Option<Play>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Play {
    pub timer: i32,
    pub level: u8,
    pub area: u8,
    pub selected_star: u8,
    pub red_coins: i8,
    pub secrets_left: u32,
    pub active_panels: u32,
}

impl Snapshot {
    pub fn capture(
        mem: &impl N64Memory,
        location: &SaveLocation,
        rom: Option<&Rom>,
        slot: u8,
    ) -> Result<Option<Self>, SnapshotError> {
        let mut code = vec![0; location.code.len()];
        mem.read_ram(location.code_addr, &mut code)?;
        if code != location.code {
            return Err(SnapshotError::HackChanged);
        }

        let play = if location.is_decomp() {
            None
        } else {
            let timer = ram_u32(mem, GLOBAL_TIMER)? as i32;
            if timer <= BOOT_FRAMES {
                return Ok(None);
            }
            Some(Play::capture(mem, timer, rom.map(Rom::behaviours))?)
        };

        let file_size = location.copy_size * 2;
        let save = ram_bytes(mem, location.buffer + file_size * slot as u32, file_size as usize)?;
        let mut checksum = [0];
        mem.read_rom(ROM_CHECKSUM, &mut checksum)?;
        Ok(Some(Self { save: SaveFile::new(save), rom_checksum: checksum[0] as u16, play }))
    }
}

impl Play {
    fn capture(mem: &impl N64Memory, timer: i32, behaviours: Option<&Behaviours>) -> Result<Self, ReadError> {
        let segment = ram_u32(mem, SEGMENT_13_ADDR)?.wrapping_add(0x8000_0000);
        let objects = active_objects(mem);
        let count = |behaviour: u32, wanted: fn(u32) -> bool| {
            let behaviour = segment.wrapping_add(behaviour);
            objects.iter().filter(|object| object.behaviour == behaviour && wanted(object.state)).count() as u32
        };
        let secrets = behaviours.map_or(&[DEFAULT_SECRET][..], |b| &b.secrets);
        let panels = behaviours.map_or(&[DEFAULT_PANEL][..], |b| &b.panels);
        Ok(Self {
            timer,
            level: ram_u8(mem, CURRENT_LEVEL)?,
            area: ram_u8(mem, CURRENT_AREA)?,
            selected_star: ram_u8(mem, SELECTED_STAR)?,
            red_coins: ram_u8(mem, RED_COINS)? as i8,
            secrets_left: secrets.iter().map(|&b| count(b, |_| true)).sum(),
            active_panels: panels.iter().map(|&b| count(b, |state| state == 1 || state == 2)).sum(),
        })
    }
}

pub fn star_texture(mem: &impl N64Memory) -> Result<[u8; 512], ReadError> {
    let bytes = ram_bytes(mem, STAR_TEXTURE, 512)?;
    Ok(bytes.try_into().expect("asked for 512 bytes"))
}

struct Object {
    behaviour: u32,
    state: u32,
}

fn active_objects(mem: &impl N64Memory) -> Vec<Object> {
    let mut objects = Vec::new();
    let mut addr = OBJECT_LIST;
    for _ in 0..MAX_OBJECTS {
        let mut words = [0; 0x260 / 4];
        if mem.read_ram(addr & !3, &mut words).is_err() {
            break;
        }
        if words[0x74 / 4] != 0 {
            objects.push(Object { behaviour: words[0x20c / 4], state: words[0xf0 / 4] });
        }
        addr = words[0x08 / 4] & 0x7fff_ffff;
        if addr == OBJECT_LIST || addr == 0 {
            break;
        }
    }
    objects
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Collectables {
    pub red_coins: Progress,
    pub secrets: Progress,
    pub panels: Progress,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub current: u32,
    pub total: u32,
}

impl Collectables {
    pub fn new(play: &Play, totals: Totals) -> Self {
        let red_coins = match totals.red_coins {
            Some(total @ 1..) => (play.red_coins as i32 + total as i32 - 8, total as i32),
            Some(0) => (play.red_coins as i32, play.red_coins as i32),
            None => (0, 0),
        };
        let clamp = |n: i32| n.max(0) as u32;
        let secrets = totals.secrets.unwrap_or(0);
        let panels = totals.panels.unwrap_or(0);
        Self {
            red_coins: Progress { current: clamp(red_coins.0), total: clamp(red_coins.1) },
            secrets: Progress { current: secrets.saturating_sub(play.secrets_left), total: secrets },
            panels: Progress { current: if totals.panels.is_some() { play.active_panels } else { 0 }, total: panels },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCATION_CODE: u32 = 0x1000;

    struct FakeGame {
        ram: Vec<u32>,
        rom: Vec<u32>,
    }

    impl FakeGame {
        fn new() -> Self {
            let mut game = Self { ram: vec![0; 0x20_0000], rom: vec![0; 16] };
            game.set(GLOBAL_TIMER, 1000);
            game.set(LOCATION_CODE, 0xc0de);
            game.rom[4] = 0xaaaa_beef;
            game
        }

        fn set(&mut self, addr: u32, value: u32) {
            self.ram[addr as usize / 4] = value;
        }

        fn add_object(&mut self, at: u32, next: u32, behaviour: u32, state: u32) {
            self.set(at + 0x08, 0x8000_0000 | next);
            self.set(at + 0x74, 1);
            self.set(at + 0xf0, state);
            self.set(at + 0x20c, behaviour);
        }
    }

    impl N64Memory for FakeGame {
        fn read_ram(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
            let at = addr as usize / 4;
            out.copy_from_slice(self.ram.get(at..at + out.len()).ok_or(ReadError { addr })?);
            Ok(())
        }
        fn read_rom(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
            let at = addr as usize / 4;
            out.copy_from_slice(self.rom.get(at..at + out.len()).ok_or(ReadError { addr })?);
            Ok(())
        }
    }

    fn vanilla() -> SaveLocation {
        SaveLocation {
            buffer: 0x20_7700,
            buffer_size: 0x200,
            copy_size: 0x38,
            code_addr: LOCATION_CODE,
            code: vec![0xc0de],
        }
    }

    #[test]
    fn reads_the_selected_save_file_and_position() {
        let mut game = FakeGame::new();
        game.set(0x20_7700 + 0x70 + 0x0c, 0x1122_3344);
        game.set(CURRENT_LEVEL & !3, 0x0009_0000);
        game.set(CURRENT_AREA & !3, 0x0000_0200);
        game.set(SELECTED_STAR & !3, 0x0300_0000);
        game.set(RED_COINS & !3, 0x0000_0500);
        let snapshot = Snapshot::capture(&game, &vanilla(), None, 1).unwrap().unwrap();
        assert_eq!(snapshot.save.bytes().len(), 0x70);
        assert_eq!(snapshot.save.byte(0x0d), 0x22);
        assert_eq!(snapshot.rom_checksum, 0xbeef);
        let play = snapshot.play.unwrap();
        assert_eq!((play.level, play.area, play.selected_star, play.red_coins), (9, 2, 3, 5));
    }

    #[test]
    fn counts_objects_by_behaviour() {
        let mut game = FakeGame::new();
        game.set(SEGMENT_13_ADDR, 0x10_0000);
        let (secret, panel) = (0x8010_0000 + DEFAULT_SECRET, 0x8010_0000 + DEFAULT_PANEL);
        game.add_object(OBJECT_LIST, 0x40_0000, secret, 0);
        game.add_object(0x40_0000, 0x40_1000, panel, 1);
        game.add_object(0x40_1000, 0x40_2000, panel, 0);
        game.add_object(0x40_2000, OBJECT_LIST, secret, 0);
        game.set(0x40_2000 + 0x74, 0);
        let play = Snapshot::capture(&game, &vanilla(), None, 0).unwrap().unwrap().play.unwrap();
        assert_eq!((play.secrets_left, play.active_panels), (1, 1));
    }

    #[test]
    fn an_object_list_that_never_ends_is_survivable() {
        let mut game = FakeGame::new();
        game.add_object(OBJECT_LIST, 0x40_0000, 0, 0);
        game.add_object(0x40_0000, 0x40_0000, 0, 0);
        assert_eq!(active_objects(&game).len(), MAX_OBJECTS);
        game.set(0x40_0008, 0x8fff_fff0);
        assert_eq!(active_objects(&game).len(), 2);
    }

    #[test]
    fn waits_for_the_game_to_boot() {
        let mut game = FakeGame::new();
        game.set(GLOBAL_TIMER, 30);
        assert_eq!(Snapshot::capture(&game, &vanilla(), None, 0), Ok(None));
    }

    #[test]
    fn notices_another_hack() {
        let mut game = FakeGame::new();
        game.set(LOCATION_CODE, 0);
        assert_eq!(Snapshot::capture(&game, &vanilla(), None, 0), Err(SnapshotError::HackChanged));
    }

    #[test]
    fn decomp_hacks_only_have_a_save_file() {
        let mut game = FakeGame::new();
        game.set(GLOBAL_TIMER, 0);
        let location = SaveLocation { buffer: 0x4_b4a0, ..vanilla() };
        assert_eq!(Snapshot::capture(&game, &location, None, 0).unwrap().unwrap().play, None);
    }

    #[test]
    fn red_coins_count_towards_the_level_total() {
        let play = |red_coins| Play {
            timer: 0,
            level: 0,
            area: 0,
            selected_star: 0,
            red_coins,
            secrets_left: 2,
            active_panels: 0,
        };
        let totals = |red_coins| Totals { red_coins, secrets: Some(5), panels: Some(0) };
        let reds = |coins, total| {
            let red = Collectables::new(&play(coins), totals(total)).red_coins;
            (red.current, red.total)
        };
        assert_eq!(reds(3, Some(8)), (3, 8));
        assert_eq!(reds(8, Some(5)), (5, 5));
        assert_eq!(reds(0, Some(5)), (0, 5));
        assert_eq!(reds(2, Some(0)), (2, 2));
        let secrets = Collectables::new(&play(0), totals(Some(0))).secrets;
        assert_eq!((secrets.current, secrets.total), (3, 5));
    }
}
