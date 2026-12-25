#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("emulator memory at {addr:#x} is unreadable")]
pub struct ReadError {
    pub addr: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("emulator memory at {addr:#x} cannot be changed")]
pub struct WriteError {
    pub addr: u32,
}

pub trait N64Memory {
    fn read_ram(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError>;
    fn read_rom(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError>;

    fn write_ram(&self, addr: u32, _: &[u32]) -> Result<(), WriteError> {
        Err(WriteError { addr })
    }

    fn can_write(&self) -> bool {
        true
    }
}

pub(crate) fn ram_u32(mem: &impl N64Memory, addr: u32) -> Result<u32, ReadError> {
    let mut word = [0];
    mem.read_ram(addr, &mut word)?;
    Ok(word[0])
}

pub(crate) fn ram_u8(mem: &impl N64Memory, addr: u32) -> Result<u8, ReadError> {
    let word = ram_u32(mem, addr & !3)?;
    Ok(word.to_be_bytes()[(addr & 3) as usize])
}

pub(crate) fn ram_bytes(mem: &impl N64Memory, addr: u32, len: usize) -> Result<Vec<u8>, ReadError> {
    let mut words = vec![0; len.div_ceil(4)];
    mem.read_ram(addr, &mut words)?;
    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    bytes.truncate(len);
    Ok(bytes)
}
