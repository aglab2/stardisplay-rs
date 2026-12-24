use std::collections::BTreeMap;

use crate::mips::{A0, A1, Interpreter};

pub const SCAN_WORDS: usize = 0x10_0000;

const VANILLA_SAVE_BUFFER: u32 = 0x20_7700;
const INSTRUCTIONS_BEFORE_CALL: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveLocation {
    pub buffer: u32,
    pub buffer_size: u32,
    pub copy_size: u32,
    pub code_addr: u32,
    pub code: Vec<u32>,
}

impl SaveLocation {
    pub fn is_decomp(&self) -> bool {
        self.buffer != VANILLA_SAVE_BUFFER
    }
}

pub fn locate(ram: &[u32]) -> Option<SaveLocation> {
    BZEROS.iter().flat_map(|code| find_code(ram, code)).find_map(|bzero| {
        let cleared = cleared_ranges(ram, bzero);
        find_buffer(ram, bzero, &cleared).or_else(|| find_offset_buffer(ram, &cleared))
    })
}

fn find_code<'a>(ram: &'a [u32], code: &'a [u32]) -> impl Iterator<Item = usize> + 'a {
    ram.windows(code.len()).enumerate().filter(move |(_, w)| *w == code).map(|(i, _)| i)
}

type Cleared = BTreeMap<u32, BTreeMap<i32, usize>>;

fn cleared_ranges(ram: &[u32], bzero: usize) -> Cleared {
    let call = 0x0c00_0000 | bzero as u32;
    let mut cleared = Cleared::new();
    for (index, _) in ram.iter().enumerate().filter(|(_, word)| **word == call) {
        let Some(start) = index.checked_sub(INSTRUCTIONS_BEFORE_CALL) else { continue };
        let mut cpu = Interpreter::new(ram, 0x8000_0000 | (start as u32) << 2);
        if (0..INSTRUCTIONS_BEFORE_CALL + 2).any(|_| cpu.step().is_err()) {
            continue;
        }
        let (addr, size) = (cpu.gpr[A0] as u32, cpu.gpr[A1]);
        if addr >> 24 == 0x80 && addr & 0xff_ffff <= 0x80_0000 && (1..=0x8000).contains(&size) {
            cleared.entry(addr).or_default().insert(size, start);
        }
    }
    cleared
}

fn location(ram: &[u32], buffer: u32, buffer_size: i32, copy_size: i32, code: usize) -> SaveLocation {
    SaveLocation {
        buffer: buffer & 0xff_ffff,
        buffer_size: buffer_size as u32,
        copy_size: copy_size as u32,
        code_addr: (code as u32) << 2,
        code: ram[code..code + INSTRUCTIONS_BEFORE_CALL].to_vec(),
    }
}

fn find_buffer(ram: &[u32], bzero: usize, cleared: &Cleared) -> Option<SaveLocation> {
    let (&addr, sizes) = cleared.iter().find(|(_, sizes)| sizes.len() == 2)?;
    let (&file_size, &code) = sizes.first_key_value()?;
    let (&buffer_size, _) = sizes.last_key_value()?;
    let double_file = file_size == 0x70 && bzero == 0xc_915c && ram.get(0x9_e6c5) == Some(&0x3406_4442);
    let copy_size = if double_file { 0x38 } else { file_size };
    Some(location(ram, addr, buffer_size, copy_size, code))
}

fn find_offset_buffer(ram: &[u32], cleared: &Cleared) -> Option<SaveLocation> {
    let single = |addr: &u32| {
        let sizes = cleared.get(addr).filter(|sizes| sizes.len() == 1)?;
        sizes.first_key_value().map(|(&size, &code)| (size, code))
    };
    let mut found = None;
    for addr in cleared.keys() {
        let Some((buffer_size, code)) = single(addr) else { continue };
        for file_addr in (4..0x20).step_by(4).map(|header| addr + header) {
            if let Some((file_size, _)) = single(&file_addr).filter(|(size, _)| *size < buffer_size) {
                found = Some(location(ram, file_addr, buffer_size, file_size, code));
            }
        }
    }
    found
}

const BZEROS: [&[u32]; 4] = [
    &[
        0x28a1_000c,
        0x1420_001d,
        0x0004_1823,
        0x3063_0003,
        0x1060_0003,
        0x00a3_2823,
        0xa880_0000,
        0x0083_2021,
        0x2401_ffe0,
        0x00a1_3824,
        0x10e0_000c,
        0x00a7_2823,
        0x00e4_3821,
        0x2484_0020,
        0xac80_ffe0,
        0xac80_ffe4,
        0xac80_ffe8,
        0xac80_ffec,
        0xac80_fff0,
        0xac80_fff4,
        0xac80_fff8,
        0x1487_fff7,
        0xac80_fffc,
        0x2401_fffc,
        0x00a1_3824,
        0x10e0_0005,
        0x00a7_2823,
        0x00e4_3821,
        0x2484_0004,
        0x1487_fffe,
        0xac80_fffc,
        0x18a0_0005,
        0x0000_0000,
        0x00a4_2821,
        0x2484_0001,
        0x1485_fffe,
        0xa080_ffff,
        0x03e0_0008,
        0x0000_0000,
    ],
    &[
        0x0004_1823,
        0x28a1_000c,
        0x1420_001d,
        0x0000_0000,
        0x3063_0003,
        0x1060_0003,
        0x00a3_2823,
        0xa880_0000,
        0x0083_2021,
        0x2401_ffe0,
        0x00a1_3824,
        0x10e0_000c,
        0x00a7_2823,
        0x00e4_3821,
        0xac80_0000,
        0xac80_0004,
        0xac80_0008,
        0xac80_000c,
        0x2484_0020,
        0xac80_fff0,
        0xac80_fff4,
        0xac80_fff8,
        0x1487_fff7,
        0xac80_fffc,
        0x2401_fffc,
        0x00a1_3824,
        0x10e0_0005,
        0x00a7_2823,
        0x00e4_3821,
        0x2484_0004,
        0x1487_fffe,
        0xac80_fffc,
        0x18a0_0005,
        0x0000_0000,
        0x00a4_2821,
        0x2484_0001,
        0x1485_fffe,
        0xa080_ffff,
        0x03e0_0008,
        0x0000_0000,
    ],
    &[
        0x0004_1823,
        0x28a1_000c,
        0x1420_0022,
        0x0000_0000,
        0x3063_0003,
        0x00a3_2823,
        0x1060_0003,
        0x0000_0000,
        0xa880_0000,
        0x0083_2021,
        0x2401_ffe0,
        0x00a1_3824,
        0x00a7_2823,
        0x10e0_000d,
        0x0000_0000,
        0x00e4_3821,
        0xac80_0000,
        0xac80_0004,
        0xac80_0008,
        0xac80_000c,
        0x2484_0020,
        0xac80_fff0,
        0xac80_fff4,
        0xac80_fff8,
        0xac80_fffc,
        0x1487_fff6,
        0x0000_0000,
        0x2401_fffc,
        0x00a1_3824,
        0x00a7_2823,
        0x10e0_0006,
        0x0000_0000,
        0x00e4_3821,
        0x2484_0004,
        0xac80_fffc,
        0x1487_fffd,
        0x0000_0000,
        0x18a0_0006,
        0x0000_0000,
        0x00a4_2821,
        0x2484_0001,
        0xa080_ffff,
        0x1485_fffd,
        0x0000_0000,
        0x03e0_0008,
        0x0000_0000,
    ],
    &[
        0x0004_1023,
        0x3042_0003,
        0x0082_1821,
        0x0080_3025,
        0x14c3_0010,
        0x24c6_0001,
        0x00a2_1023,
        0x0060_3025,
        0x0062_4021,
        0x0106_3823,
        0x2ce7_0004,
        0x50e0_000b,
        0x24c6_0004,
        0x0002_1082,
        0x0002_1080,
        0x0043_1021,
        0x0085_2021,
        0x5482_0007,
        0x2442_0001,
        0x03e0_0008,
        0x0000_0000,
        0x1000_ffee,
        0xa0c0_ffff,
        0x1000_fff1,
        0xacc0_fffc,
        0x1000_fff7,
        0xa040_ffff,
    ],
];
