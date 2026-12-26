use crate::icon::Icon;
use crate::layout::{Layout, Row, Side};
use crate::levels;

const LEVEL_TABLE: usize = 0x2a_c094;
const LEVEL_TABLE_ENTRY: usize = 0x14;
const MAIN_SCRIPT: usize = 0x2a_bca0;
const DEFAULT_BEHAVIOURS: (u32, u32) = (0x21_9e00, 0x21_f4c0);
const STAR_TEXTURE: usize = 0x80_7956;

const RED_COIN_CALL: u32 = 0x802f_2f2c;
const SECRET_CALL: u32 = 0x802f_31bc;
const PANEL_CALL: u32 = 0x802a_8238;

const BOX_KINDS: usize = 0x63;
const MAX_SCRIPT_DEPTH: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the ROM does not have the expected structure")]
pub struct BadRom;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Behaviours {
    pub red_coins: Vec<u32>,
    pub secrets: Vec<u32>,
    pub panels: Vec<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub red_coins: Option<u32>,
    pub secrets: Option<u32>,
    pub panels: Option<u32>,
}

pub struct Rom {
    data: Vec<u8>,
    behaviours: Behaviours,
    boxes: Vec<Option<BoxContent>>,
}

#[derive(Clone, Copy)]
struct BoxContent {
    param1: u8,
    param2: u8,
    behaviour: u32,
}

impl Rom {
    pub fn new(mut data: Vec<u8>) -> Self {
        match data.get(..4) {
            Some([0x40, 0x12, 0x37, 0x80]) => data.as_chunks_mut::<4>().0.iter_mut().for_each(|w| w.reverse()),
            Some([0x37, 0x80, 0x40, 0x12]) => data.as_chunks_mut::<2>().0.iter_mut().for_each(|h| h.reverse()),
            _ => {}
        }
        let mut rom = Self { data, behaviours: Behaviours::default(), boxes: Vec::new() };
        if let Ok((boxes, behaviours)) = rom.scan() {
            rom.boxes = boxes;
            rom.behaviours = behaviours;
        }
        rom
    }

    pub fn name(&self) -> String {
        let raw = self.data.get(0x20..0x34).unwrap_or_default();
        String::from_utf8_lossy(raw).trim().trim_end_matches('\0').trim().to_owned()
    }

    pub fn behaviours(&self) -> &Behaviours {
        &self.behaviours
    }

    pub fn totals(&self, level: u8, area: u8, star: u8) -> Totals {
        let Some(level) = levels::by_id(level) else {
            return Totals { red_coins: Some(0), secrets: Some(0), panels: Some(0) };
        };
        let count = |behaviours: &[u32]| {
            let entry = self.level_entry(level.rom_index).ok()?;
            behaviours.iter().try_fold(0, |sum, &behaviour| {
                let mut search = Search { rom: self, behaviour, star, area: area.max(1), current_area: 0 };
                Some(sum + search.count(entry.start, entry.end, entry.script, 0).ok()?)
            })
        };
        Totals {
            red_coins: count(&self.behaviours.red_coins),
            secrets: count(&self.behaviours.secrets),
            panels: count(&self.behaviours.panels),
        }
    }

    pub fn star_icon(&self) -> Result<Icon, BadRom> {
        Ok(Icon::from_rgba16(self.array(STAR_TEXTURE)?))
    }

    pub fn import_star_masks(&self, layout: &mut Layout) -> Result<(), BadRom> {
        let mut masks = Vec::new();
        for side in [Side::Left, Side::Right] {
            let known = if side == Side::Left { 0x80 } else { 0 };
            for row in layout.rows(side) {
                let Row::Course(course) = row else { continue };
                let level = course.stars().and_then(|stars| levels::by_save_offset(stars.offset));
                masks.push(level.map(|level| self.star_mask(known, level.rom_index)).transpose()?);
            }
        }
        let mut masks = masks.into_iter();
        for side in [Side::Left, Side::Right] {
            for course in layout.courses_mut(side) {
                let mask = masks.next().flatten();
                if let (Some(stars), Some(mask)) = (course.data.first_mut(), mask) {
                    stars.mask = mask;
                }
            }
        }
        Ok(())
    }

    fn array<const N: usize>(&self, at: usize) -> Result<&[u8; N], BadRom> {
        self.data.get(at..).and_then(|rest| rest.first_chunk()).ok_or(BadRom)
    }

    fn u8(&self, at: usize) -> Result<u8, BadRom> {
        self.data.get(at).copied().ok_or(BadRom)
    }

    fn u32(&self, at: usize) -> Result<u32, BadRom> {
        self.array(at).map(|bytes| u32::from_be_bytes(*bytes))
    }

    fn scan(&self) -> Result<(Vec<Option<BoxContent>>, Behaviours), BadRom> {
        let boxes = self.read_boxes()?;
        let (start, end) = self.behaviour_segment()?;
        let size = end.checked_sub(start).ok_or(BadRom)? as usize;
        let start = start as usize;
        let segment = self.data.get(start..).unwrap_or_default();
        let segment = &segment[..size.min(segment.len())];

        let find = |call: u32| -> Result<Vec<u32>, BadRom> {
            let calls = segment.as_chunks::<4>().0.iter().enumerate().filter(|(_, word)| **word == call.to_be_bytes());
            calls.map(|(index, _)| self.script_start(start, index as u32 * 4)).collect()
        };
        let behaviours =
            Behaviours { red_coins: find(RED_COIN_CALL)?, secrets: find(SECRET_CALL)?, panels: find(PANEL_CALL)? };
        Ok((boxes, behaviours))
    }

    fn script_start(&self, segment: usize, call: u32) -> Result<u32, BadRom> {
        const MAX_WORDS: u32 = 0x28;
        for back in 0..MAX_WORDS {
            let at = (segment + call as usize).checked_sub(back as usize * 4).ok_or(BadRom)?;
            let [command, group, ..] = *self.array::<4>(at)?;
            if (command == 0 && (1..=0x0c).contains(&group)) || back == MAX_WORDS - 1 {
                return Ok(call.wrapping_sub(back * 4));
            }
        }
        unreachable!("the last iteration always returns")
    }

    fn behaviour_segment(&self) -> Result<(u32, u32), BadRom> {
        let mut segment = DEFAULT_BEHAVIOURS;
        for index in 0..0x20 {
            let at = MAIN_SCRIPT + index * 0xc;
            let command = self.array::<0xc>(at)?;
            if command[0] == 0x1d {
                break;
            }
            if command[3] == 0x13 {
                segment = (self.u32(at + 4)?, self.u32(at + 8)?);
            }
        }
        Ok(segment)
    }

    fn read_boxes(&self) -> Result<Vec<Option<BoxContent>>, BadRom> {
        let extended = self.u8(0x7_c8e3)? == 0x40;
        let mut at = if extended { 0x120_4000 } else { 0xe_bba0 };
        let mut boxes = vec![None; BOX_KINDS];
        loop {
            let [kind, param1, param2, _model] = *self.array::<4>(at)?;
            let behaviour = self.u32(at + 4)?;
            let Some(slot) = boxes.get_mut(kind as usize) else { return Ok(boxes) };
            *slot = Some(BoxContent { param1, param2, behaviour });
            at += 8;
        }
    }

    fn level_entry(&self, rom_index: u32) -> Result<LevelEntry, BadRom> {
        let at = LEVEL_TABLE + rom_index as usize * LEVEL_TABLE_ENTRY;
        Ok(LevelEntry {
            start: self.u32(at + 4)? as i32,
            end: self.u32(at + 8)? as i32,
            script: (self.u32(at + 0xc)? & 0xffff) as i32,
        })
    }

    fn star_mask(&self, known: u8, rom_index: u32) -> Result<u8, BadRom> {
        let LevelEntry { start, end, .. } = self.level_entry(rom_index)?;
        let mut mask = known;
        for at in start..end {
            let at = usize::try_from(at).map_err(|_| BadRom)?;
            if self.u8(at)? != 0x24 {
                continue;
            }
            let Ok(&behaviour) = self.array::<3>(at + 0x15) else { continue };
            let behaviour = u32::from_be_bytes([0, behaviour[0], behaviour[1], behaviour[2]]);
            let param1 = self.u8(at + 0x10);
            match behaviour {
                b if STAR_BEHAVIOURS.contains(&b) => {
                    let star = param1?;
                    if star <= 6 {
                        mask |= 1 << star;
                    }
                }
                KOOPA_THE_QUICK => {
                    let star = param1?;
                    if star == 1 || star == 2 {
                        mask |= 1 << star;
                    }
                }
                EXCLAMATION_BOX => {
                    let kind = self.u8(at + 0x11)?;
                    if kind == 8 {
                        let star = param1?;
                        if star <= 6 {
                            mask |= 1 << star;
                        }
                    } else if let Some(Some(content)) = self.boxes.get(kind as usize)
                        && content.behaviour == 0x1300_07f8
                        && content.param1 <= 6
                    {
                        mask |= 1u32.wrapping_shl(content.param2 as u32) as u8;
                    }
                }
                _ => {}
            }
        }
        Ok(mask)
    }
}

const STAR_BEHAVIOURS: [u32; 12] = [
    0x00_3e3c, // star
    0x00_3e8c, // red coin star
    0x00_3efc, // hidden star
    0x00_2bb8, // King Whomp
    0x00_01f4, // King Bob-omb
    0x00_3660, // Big Bully
    0x00_2768, // Big Boo on the balcony
    0x00_2088, // racing penguin
    0x00_2790, // Big Boo
    0x00_4898, // Wiggler
    0x00_4dbc, // Snowman's head
    0x00_52b4, // Eyerok
];
const KOOPA_THE_QUICK: u32 = 0x00_4580;
const EXCLAMATION_BOX: u32 = 0x00_2250;

struct LevelEntry {
    start: i32,
    end: i32,
    script: i32,
}

struct Search<'a> {
    rom: &'a Rom,
    behaviour: u32,
    star: u8,
    area: u8,
    current_area: u8,
}

impl Search<'_> {
    fn count(&mut self, start: i32, end: i32, script: i32, depth: u32) -> Result<u32, BadRom> {
        if start < 0 || depth > MAX_SCRIPT_DEPTH {
            return Ok(0);
        }
        let rom = self.rom;
        let mut segment_e = (0, 0);
        let mut found = 0;
        let mut offset = start.wrapping_add(script);
        while offset < end {
            let at = usize::try_from(offset).map_err(|_| BadRom)?;
            let (Ok(command), Ok(length)) = (rom.u8(at), rom.u8(at + 1)) else { return Ok(found) };
            if length == 0 || command == 0x02 || command == 0x07 {
                return Ok(found);
            }
            match command {
                0x05 | 0x06 => {
                    let Ok(segment) = rom.u8(at + 4) else { return Ok(found) };
                    if segment == 0x13 || segment == 0x0e {
                        let target = i16::from_be_bytes(*rom.array(at + 6)?) as i32;
                        let (start, end) = if segment == 0x0e { segment_e } else { (start, end) };
                        found += self.count(start, end, target, depth + 1)?;
                        if command == 0x05 {
                            return Ok(found);
                        }
                    }
                }
                0x1f => match rom.u8(at + 2) {
                    Ok(area) => self.current_area = area,
                    Err(_) => return Ok(found),
                },
                0x20 => self.current_area = 0,
                0x24 if self.current_area == self.area => {
                    let Ok(acts) = rom.u8(at + 2) else { return Ok(found) };
                    let in_every_act = acts & 31 == 31;
                    if in_every_act || acts as u32 & 1u32.wrapping_shl(self.star as u32) != 0 {
                        found += (rom.u32(at + 0x14)? & 0xff_ffff == self.behaviour) as u32;
                    }
                }
                0x17 => match (rom.u8(at + 3), rom.u32(at + 4), rom.u32(at + 8)) {
                    (Ok(0x0e), Ok(start), Ok(end)) => segment_e = (start as i32, end as i32),
                    (Ok(0x0e), ..) | (Err(_), ..) => return Ok(found),
                    _ => {}
                },
                _ => {}
            }
            offset += length as i32;
        }
        Ok(found)
    }
}
