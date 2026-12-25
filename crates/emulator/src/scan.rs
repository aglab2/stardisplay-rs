const PAGE: usize = 0x1000;
pub const MIN_REGION: u64 = 0x40_0000;
const STARTS: [usize; 3] = [0, 0x10, 0x40];
const EXCEPTION_VECTORS: [usize; 4] = [0, 0x80, 0x100, 0x180];
const RAM_HEAD: usize = 0x190;

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub start: u64,
    pub end: u64,
    pub owner: u64,
}

pub fn join(regions: impl IntoIterator<Item = Region>, smallest: u64) -> Vec<(u64, u64)> {
    let mut joined: Vec<Region> = Vec::new();
    for region in regions {
        match joined.last_mut() {
            Some(last) if last.end == region.start && last.owner == region.owner => last.end = region.end,
            _ => joined.push(region),
        }
    }
    let large = joined.into_iter().filter(|region| region.end - region.start >= smallest);
    large.map(|region| (region.start, region.end)).collect()
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..)?.first_chunk().map(|bytes| u32::from_le_bytes(*bytes))
}

fn is_exception_handler(data: &[u8], start: usize) -> bool {
    let words = [0, 4, 8, 12].map(|at| word(data, start + at));
    let [Some(lui), Some(addiu), Some(jr), Some(nop)] = words else { return false };
    lui & 0xffff_f000 == 0x3c1a_8000 && addiu >> 16 == 0x275a && jr == 0x0340_0008 && nop == 0
}

// The ROM contains the handler too, but only once
pub fn is_ram(data: &[u8]) -> bool {
    EXCEPTION_VECTORS.iter().all(|&vector| is_exception_handler(data, vector))
}

pub fn is_rom(data: &[u8]) -> bool {
    word(data, 0) == Some(0x8037_1240)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Found {
    pub ram: Option<u64>,
    pub rom: Option<u64>,
}

impl Found {
    fn is_complete(&self) -> bool {
        self.ram.is_some() && self.rom.is_some()
    }

    fn check(&mut self, addr: u64, data: &[u8]) {
        if self.ram.is_none() && is_ram(data) {
            self.ram = Some(addr);
        }
        if self.rom.is_none() && is_rom(data) {
            self.rom = Some(addr);
        }
    }
}

pub fn scan(regions: &[(u64, u64)], read: impl Fn(u64, &mut [u8]) -> bool) -> Found {
    let mut found = Found::default();
    let mut head = [0; STARTS[2] + RAM_HEAD];
    for &(start, end) in regions {
        for page in (start..end).step_by(PAGE) {
            if found.is_complete() {
                return found;
            }
            if read(page, &mut head) {
                STARTS.iter().for_each(|&at| found.check(page + at as u64, &head[at..]));
            }
        }
    }
    const CHUNK: usize = 0x10_0000;
    let mut chunk = vec![0; CHUNK + RAM_HEAD];
    for &(start, end) in regions {
        for base in (start..end).step_by(CHUNK) {
            if found.is_complete() {
                return found;
            }
            let len = chunk.len().min((end - base) as usize);
            if read(base, &mut chunk[..len]) {
                (0..len.min(CHUNK)).step_by(8).for_each(|at| found.check(base + at as u64, &chunk[at..len]));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAM: [u32; 4] = [0x3c1a_8032, 0x275a_7650, 0x0340_0008, 0];

    fn put_handler(memory: &mut [u8], at: usize) {
        for (i, word) in RAM.iter().enumerate() {
            memory[at + i * 4..][..4].copy_from_slice(&word.to_le_bytes());
        }
    }

    fn search(ram_at: usize, rom_at: usize) -> Found {
        let mut memory = vec![0u8; 0x30_0000];
        for vector in EXCEPTION_VECTORS {
            put_handler(&mut memory, ram_at + vector);
        }
        put_handler(&mut memory, rom_at + 0x640);
        memory[rom_at..][..4].copy_from_slice(&0x8037_1240u32.to_le_bytes());
        const BASE: u64 = 0x7f00_0000_0000;
        let found = scan(&[(BASE, BASE + memory.len() as u64)], |addr, out| {
            let at = (addr - BASE) as usize;
            memory.get(at..at + out.len()).map(|data| out.copy_from_slice(data)).is_some()
        });
        Found { ram: found.ram.map(|a| a - BASE), rom: found.rom.map(|a| a - BASE) }
    }

    #[test]
    fn finds_memory_wherever_it_starts() {
        assert_eq!(search(0x5000, 0x20_0010), Found { ram: Some(0x5000), rom: Some(0x20_0010) });
        assert_eq!(search(0x5040, 0x9120), Found { ram: Some(0x5040), rom: Some(0x9120) });
        assert_eq!(search(0x10_0000 - 0x100, 0x9120), Found { ram: Some(0x10_0000 - 0x100), rom: Some(0x9120) });
    }

    #[test]
    fn the_handler_inside_the_rom_is_not_ram() {
        assert_eq!(search(0x20_0668, 0x5020), Found { ram: Some(0x20_0668), rom: Some(0x5020) });
    }

    #[test]
    fn the_big_endian_rom_of_ares_is_passed_over() {
        let mut memory = vec![0u8; 0x3000];
        memory[0x1040..][..4].copy_from_slice(&0x8037_1240u32.to_be_bytes());
        memory[0x2000..][..4].copy_from_slice(&0x8037_1240u32.to_le_bytes());
        let found = scan(&[(0, 0x3000)], |addr, out| {
            memory.get(addr as usize..addr as usize + out.len()).map(|data| out.copy_from_slice(data)).is_some()
        });
        assert_eq!(found.rom, Some(0x2000));
    }
}
