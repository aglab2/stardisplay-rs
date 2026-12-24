//! Reproduces the original's interpreter, flaws included, because the results it gives on
//! real hacks are what the save buffer heuristic was tuned on. The notable ones:
//! load and store offsets are scaled by 4, halfword loads ignore bit 1 of the address,
//! DIV swaps its results, SLL is not implemented, and register 0 can be written.

const STACK_WORDS: u32 = 0x4000;

pub const A0: usize = 4;
pub const A1: usize = 5;

#[derive(Debug)]
pub struct OutOfRam;

pub struct Interpreter<'a> {
    ram: &'a [u32],
    pub gpr: [i32; 32],
    lo: i32,
    hi: i32,
    pub pc: u32,
}

impl<'a> Interpreter<'a> {
    pub fn new(ram: &'a [u32], pc: u32) -> Self {
        Self { ram, gpr: [0; 32], lo: 0, hi: 0, pc }
    }

    fn read(&self, addr: u32) -> Option<u32> {
        let index = (addr & 0x00ff_ffff) / 4;
        match addr >> 24 {
            0x80 => self.ram.get(index as usize).copied(),
            // Stores never reach the stack in the original, so it always reads as zero
            0x81 if index < STACK_WORDS => Some(0),
            _ => None,
        }
    }

    pub fn step(&mut self) -> Result<(), OutOfRam> {
        let inst = self.read(self.pc).ok_or(OutOfRam)?;
        self.pc = self.pc.wrapping_add(4);
        self.execute(inst);
        Ok(())
    }

    fn execute(&mut self, inst: u32) -> Option<()> {
        let rs = self.gpr[(inst >> 21 & 31) as usize];
        let rt = self.gpr[(inst >> 16 & 31) as usize];
        let imm = inst as u16 as i16 as i32;
        let uimm = inst as u16 as i32;

        let op = inst >> 26;
        if op == 0 {
            return self.execute_special(inst, rs, rt);
        }

        let value = match op {
            0x08 | 0x09 => rs.wrapping_add(imm),
            0x0a => (rs < imm) as i32,
            0x0b => ((rs as u32) < uimm as u32) as i32,
            0x0c => rs & imm,
            0x0d => rs | uimm,
            0x0e => rs ^ uimm,
            0x0f => imm << 16,
            0x20 | 0x21 | 0x23 | 0x24 | 0x25 | 0x27 => {
                let addr = (imm << 2).wrapping_add(rs) as u32;
                let word = self.read(addr)?;
                let byte = word >> (24 - (addr & 3) * 8);
                let half = word >> (16 - (addr & 1) * 16);
                match op {
                    0x20 => byte as u16 as i32,
                    0x24 => byte as u8 as i32,
                    0x21 => half as u16 as i16 as i32,
                    0x25 => half as u16 as i32,
                    _ => word as i32,
                }
            }
            _ => return None,
        };
        self.gpr[(inst >> 16 & 31) as usize] = value;
        Some(())
    }

    fn execute_special(&mut self, inst: u32, rs: i32, rt: i32) -> Option<()> {
        let shift = inst >> 6 & 31;
        let value = match inst & 63 {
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
                (self.lo, self.hi) = (rs.checked_rem(rt)?, rs.checked_div(rt)?);
                return Some(());
            }
            0x1b => {
                let (a, b) = (rs as u32, rt as u32);
                (self.lo, self.hi) = (a.checked_rem(b)? as i32, a.checked_div(b)? as i32);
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
