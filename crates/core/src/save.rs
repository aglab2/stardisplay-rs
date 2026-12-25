use crate::layout::{Layout, StarData};

const VANILLA_COPY: usize = 0x38;
const FLAGS: usize = 0x08;
const MENU_DATA: usize = 0x40;
const EEPROM_4K: usize = 0x200;
const COURSE_STARS: usize = 0x0c;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFile(Vec<u8>);

impl SaveFile {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn empty(len: usize) -> Self {
        Self(vec![0; len])
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn byte(&self, offset: u32) -> u8 {
        self.0.get(offset as usize).copied().unwrap_or(0)
    }

    pub fn collected(&self, stars: StarData) -> u8 {
        self.byte(stars.offset) & stars.mask
    }

    pub fn star_count(&self, layout: &Layout) -> u32 {
        layout.star_data().map(|stars| (self.collected(stars) & layout.shown_mask()).count_ones()).sum()
    }

    pub fn toggle(&mut self, offset: u32, bits: u8) {
        if let Some(byte) = self.0.get_mut(offset as usize) {
            *byte ^= bits;
        }
    }

    pub fn flags(&self) -> [u8; 3] {
        [1, 2, 3].map(|at| self.byte(FLAGS as u32 + at))
    }

    pub(crate) fn toggle_flags(&mut self, bits: [u8; 3]) {
        for (at, bits) in (FLAGS as u32 + 1..).zip(bits) {
            self.toggle(at, bits);
        }
    }

    fn set(&mut self, offset: usize, bits: u8) {
        if let Some(byte) = self.0.get_mut(offset) {
            *byte |= bits;
        }
    }

    pub fn complete(&mut self, layout: &Layout) {
        for stars in layout.star_data() {
            self.set(stars.offset as usize, stars.mask);
        }
        self.set(FLAGS + 3, 0xff);
        self.set(FLAGS + 2, 0xff);
        self.set(FLAGS + 1, 0x10);
        if self.0.len() / 2 == VANILLA_COPY {
            (COURSE_STARS + 1..COURSE_STARS + 25).for_each(|offset| self.set(offset, 0x80));
        }
    }

    pub fn to_eeprom(&self) -> Vec<u8> {
        let mut copy = self.0[..self.0.len() / 2].to_vec();
        if let Some(checksum_at) = copy.len().checked_sub(2)
            && checksum_at >= 2
        {
            copy[checksum_at - 2..checksum_at].copy_from_slice(b"DA");
            let sum = copy[..checksum_at].iter().fold(0u16, |sum, &b| sum.wrapping_add(b as u16));
            copy[checksum_at..].copy_from_slice(&sum.to_be_bytes());
        }
        copy.repeat(2)
    }

    pub fn export(&self, slot: u8, mut eeprom: Vec<u8>) -> Vec<u8> {
        let file = self.to_eeprom();
        let len = (4 * file.len() + MENU_DATA).max(EEPROM_4K);
        eeprom.resize(eeprom.len().max(len), 0);
        eeprom[slot as usize * file.len()..][..file.len()].copy_from_slice(&file);
        eeprom
    }

    /// Every byte is ORed, coin scores and checksums included. That garbles them, but it is what
    /// the C# client does and mixed Rooms must agree. See ADR 0001.
    pub fn merge(&mut self, received: &[u8]) -> Merge {
        let mut merge = Merge { gained: vec![0; self.0.len()], sender_is_behind: false };
        for ((mine, &theirs), gained) in self.0.iter_mut().zip(received).zip(&mut merge.gained) {
            merge.sender_is_behind |= *mine & !theirs != 0;
            *gained = theirs & !*mine;
            *mine |= theirs;
        }
        merge
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Merge {
    pub gained: Vec<u8>,
    pub sender_is_behind: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merging_ors_every_byte_like_the_csharp_client() {
        let mut mine = SaveFile::new(vec![0b01, 50, 0]);
        let merge = mine.merge(&[0b10, 77, 0]);
        assert_eq!(mine.bytes(), [0b11, 127, 0]);
        assert_eq!(merge.gained, [0b10, 77 & !50, 0]);
        assert!(merge.sender_is_behind);
    }

    #[test]
    fn a_sender_who_has_everything_is_not_behind() {
        let mut mine = SaveFile::new(vec![0b01]);
        assert!(!mine.merge(&[0b11]).sender_is_behind);
    }

    #[test]
    fn merging_files_of_different_sizes_keeps_ours() {
        let mut mine = SaveFile::new(vec![1, 1]);
        mine.merge(&[2]);
        assert_eq!(mine.bytes(), [3, 1]);
        mine.merge(&[4, 4, 4]);
        assert_eq!(mine.bytes(), [7, 5]);
    }

    #[test]
    fn a_completed_file_has_every_star_and_valid_copies() {
        let layout = Layout::default();
        let mut save = SaveFile::empty(0x70);
        assert_eq!(save.star_count(&layout), 0);
        save.complete(&layout);
        assert_eq!(save.star_count(&layout), layout.star_total());

        let eeprom = save.to_eeprom();
        let (first, second) = eeprom.split_at(0x38);
        assert_eq!(first, second);
        assert_eq!(&first[0x34..0x36], b"DA");
        let sum: u16 = first[..0x36].iter().map(|&b| b as u16).sum();
        assert_eq!(first[0x36..], sum.to_be_bytes());
    }

    #[test]
    fn exporting_changes_one_slot() {
        let save = SaveFile::new(vec![3; 0x70]);
        let short = save.export(1, vec![7; 0x100]);
        assert_eq!(short.len(), 0x200);
        assert!(short[..0x70].iter().chain(&short[0xe0..0x100]).all(|&byte| byte == 7));
        assert_eq!(short[0x70..0xe0], save.to_eeprom());
        assert!(short[0x100..].iter().all(|&byte| byte == 0));
        let long = save.export(3, vec![7; 0x800]);
        assert_eq!((long.len(), &long[0x150..0x1c0]), (0x800, &save.to_eeprom()[..]));
        assert_eq!(SaveFile::empty(0x200).export(0, Vec::new()).len(), 0x840);
    }

    #[test]
    fn stars_outside_the_file_are_not_collected() {
        let mut save = SaveFile::empty(4);
        save.toggle(100, 1);
        assert_eq!(save.collected(StarData { offset: 100, mask: 0xff }), 0);
    }
}
