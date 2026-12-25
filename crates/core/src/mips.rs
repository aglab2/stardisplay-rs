use std::collections::BTreeMap;

const STACK_WORDS: u32 = 0x4000;
const STACK_POINTER: i32 = 0x8100_8000_u32 as i32;

const SP: usize = 29;

pub const A0: usize = 4;
pub const A1: usize = 5;

#[derive(Debug)]
pub struct OutOfRam;

pub struct Interpreter<'a> {
    ram: &'a [u32],
    stored: BTreeMap<u32, u32>,
    pub gpr: [i32; 32],
    lo: i32,
    hi: i32,
    pub pc: u32,
}

impl<'a> Interpreter<'a> {
    pub fn new(ram: &'a [u32], pc: u32) -> Self {
        let mut gpr = [0; 32];
        gpr[SP] = STACK_POINTER;
        Self { ram, stored: BTreeMap::new(), gpr, lo: 0, hi: 0, pc }
    }

    fn read(&self, addr: u32) -> Option<u32> {
        if let Some(word) = self.stored.get(&(addr & !3)) {
            return Some(*word);
        }
        let index = (addr & 0x00ff_ffff) / 4;
        match addr >> 24 {
            0x80 => self.ram.get(index as usize).copied(),
            0x81 if index < STACK_WORDS => Some(0),
            _ => None,
        }
    }

    fn write(&mut self, addr: u32, value: i32, size: u32) -> Option<()> {
        let shift = (4 - size - (addr & (4 - size))) * 8;
        let mask = (u32::MAX >> (32 - size * 8)) << shift;
        let word = self.read(addr)? & !mask | (value as u32) << shift & mask;
        self.stored.insert(addr & !3, word);
        Some(())
    }

    pub fn step(&mut self) -> Result<(), OutOfRam> {
        let inst = self.read(self.pc).ok_or(OutOfRam)?;
        self.pc = self.pc.wrapping_add(4);
        self.execute(inst);
        self.gpr[0] = 0;
        Ok(())
    }

    fn execute(&mut self, inst: u32) -> Option<()> {
        let rs = self.gpr[(inst >> 21 & 31) as usize];
        let rt = self.gpr[(inst >> 16 & 31) as usize];
        let imm = inst as u16 as i16 as i32;
        let uimm = inst as u16 as i32;
        let addr = rs.wrapping_add(imm) as u32;

        let op = inst >> 26;
        if op == 0 {
            return self.execute_special(inst, rs, rt);
        }

        let value = match op {
            0x08 | 0x09 => rs.wrapping_add(imm),
            0x0a => (rs < imm) as i32,
            0x0b => ((rs as u32) < imm as u32) as i32,
            0x0c => rs & uimm,
            0x0d => rs | uimm,
            0x0e => rs ^ uimm,
            0x0f => imm << 16,
            0x20 | 0x21 | 0x23 | 0x24 | 0x25 | 0x27 => {
                let word = self.read(addr)?;
                let byte = word >> (24 - (addr & 3) * 8);
                let half = word >> (16 - (addr & 2) * 8);
                match op {
                    0x20 => byte as u8 as i8 as i32,
                    0x24 => byte as u8 as i32,
                    0x21 => half as u16 as i16 as i32,
                    0x25 => half as u16 as i32,
                    _ => word as i32,
                }
            }
            0x28 => return self.write(addr, rt, 1),
            0x29 => return self.write(addr, rt, 2),
            0x2b => return self.write(addr, rt, 4),
            _ => return None,
        };
        self.gpr[(inst >> 16 & 31) as usize] = value;
        Some(())
    }

    fn execute_special(&mut self, inst: u32, rs: i32, rt: i32) -> Option<()> {
        let shift = inst >> 6 & 31;
        let value = match inst & 63 {
            0x00 => rt << shift,
            0x02 => (rt as u32 >> shift) as i32,
            0x03 => rt >> shift,
            0x04 => rt.wrapping_shl(rs as u32),
            0x06 => (rt as u32).wrapping_shr(rs as u32) as i32,
            0x07 => rt.wrapping_shr(rs as u32),
            0x10 => self.hi,
            0x12 => self.lo,
            0x11 => {
                self.hi = rs;
                return Some(());
            }
            0x13 => {
                self.lo = rs;
                return Some(());
            }
            0x18 => {
                let v = rs as i64 * rt as i64;
                (self.lo, self.hi) = (v as i32, (v >> 32) as i32);
                return Some(());
            }
            0x19 => {
                let v = rs as u32 as u64 * rt as u32 as u64;
                (self.lo, self.hi) = (v as i32, (v >> 32) as i32);
                return Some(());
            }
            0x1a => {
                (self.lo, self.hi) = (rs.checked_div(rt)?, rs.checked_rem(rt)?);
                return Some(());
            }
            0x1b => {
                let (a, b) = (rs as u32, rt as u32);
                (self.lo, self.hi) = (a.checked_div(b)? as i32, a.checked_rem(b)? as i32);
                return Some(());
            }
            0x20 | 0x21 => rs.wrapping_add(rt),
            0x22 | 0x23 => rs.wrapping_sub(rt),
            0x24 => rs & rt,
            0x25 => rs | rt,
            0x26 => rs ^ rt,
            0x27 => !(rs | rt),
            0x2a => (rs < rt) as i32,
            0x2b => ((rs as u32) < rt as u32) as i32,
            _ => return None,
        };
        self.gpr[(inst >> 11 & 31) as usize] = value;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V0: usize = 2;
    const V1: usize = 3;
    const DATA: u32 = 0x40;

    fn run(code: &[u32]) -> Interpreter<'static> {
        let mut ram = vec![0; 0x20];
        ram[..code.len()].copy_from_slice(code);
        ram[DATA as usize / 4..][..2].copy_from_slice(&[0x1122_8344, 0x5566_f788]);
        let mut cpu = Interpreter::new(ram.leak(), 0x8000_0000);
        code.iter().for_each(|_| cpu.step().unwrap());
        cpu
    }

    #[test]
    fn loads_use_byte_offsets_and_signs() {
        let load = |op: u32, offset: u32| run(&[0x3c02_8000, op << 26 | 2 << 21 | 3 << 16 | (DATA + offset)]).gpr[V1];
        assert_eq!(load(0x23, 4), 0x5566_f788);
        assert_eq!([load(0x20, 1), load(0x20, 2), load(0x24, 2)], [0x22, 0x83 - 0x100, 0x83]);
        assert_eq!([load(0x21, 0), load(0x21, 2), load(0x25, 2)], [0x1122, 0x8344 - 0x1_0000, 0x8344]);
        assert_eq!(load(0x21, 6), 0xf788 - 0x1_0000);
    }

    #[test]
    fn stores_reach_the_stack_and_memory() {
        let cpu = run(&[0x2402_1234, 0xafa2_0010, 0xa3a2_0010, 0xa7a2_0012, 0x8fa3_0010]);
        assert_eq!(cpu.gpr[V1], 0x3400_1234);
        let cpu = run(&[0x3c02_8000, 0xa040_0041, 0x8c43_0040]);
        assert_eq!(cpu.gpr[V1], 0x1100_8344);
        assert_eq!(run(&[0x2402_1234, 0xac02_0000, 0x8c03_0000]).gpr[V1], 0);
    }

    #[test]
    fn arithmetic_follows_the_manual() {
        let cpu = run(&[0x2402_0017, 0x2403_0005, 0x0043_001a, 0x0000_1012, 0x0000_1810]);
        assert_eq!((cpu.gpr[V0], cpu.gpr[V1]), (4, 3));
        assert_eq!(run(&[0x2402_0003, 0x0002_1100]).gpr[V0], 0x30);
        assert_eq!(run(&[0x2402_ffff, 0x3043_8000]).gpr[V1], 0x8000);
        assert_eq!(run(&[0x2402_0005, 0x2c43_ffff]).gpr[V1], 1);
        assert_eq!(run(&[0x2400_0005]).gpr[0], 0);
    }
}
