pub struct Level {
    pub id: u8,
    pub save_offset: u32,
    pub rom_index: u32,
    pub name: &'static str,
}

pub fn by_id(id: u8) -> Option<&'static Level> {
    LEVELS.iter().find(|level| level.id == id)
}

pub fn by_save_offset(offset: u32) -> Option<&'static Level> {
    LEVELS.iter().find(|level| level.save_offset == offset)
}

const fn level(id: u8, save_offset: u32, rom_index: u32, name: &'static str) -> Level {
    Level { id, save_offset, rom_index, name }
}

#[rustfmt::skip]
pub const LEVELS: [Level; 31] = [
    level(0x04, 16, 0, "Haunted House"),
    level(0x05, 15, 1, "Cool Cool Mountain"),
    level(0x06, 8, 2, "Inside Castle"),
    level(0x07, 17, 3, "Hazy Maze Cave"),
    level(0x08, 19, 4, "Shifting Sand Land"),
    level(0x09, 12, 5, "Bob-Omb's Battlefield"),
    level(0x0a, 21, 6, "Snow Man's land"),
    level(0x0b, 22, 7, "Wet Dry World"),
    level(0x0c, 14, 8, "Jolly Roger Bay"),
    level(0x0d, 24, 9, "Tiny Huge Island"),
    level(0x0e, 25, 10, "Tick Tock Clock"),
    level(0x0f, 26, 11, "Rainbow Ride"),
    level(0x10, 8, 12, "Castle Grounds"),
    level(0x11, 27, 13, "Bowser First Course"),
    level(0x12, 33, 14, "Vanish Cap"),
    level(0x13, 28, 15, "Bowser's Fire Sea"),
    level(0x14, 35, 16, "Secret Aquarium"),
    level(0x15, 29, 17, "Bowser Third Course"),
    level(0x16, 18, 18, "Lethal Lava Land"),
    level(0x17, 20, 19, "Dire Dire Docks"),
    level(0x18, 13, 20, "Whomp's Fortress"),
    level(0x19, 36, 21, "Picture at the end"),
    level(0x1a, 8, 22, "Castle Courtyard"),
    level(0x1b, 30, 23, "Peach's Secret Slide"),
    level(0x1c, 31, 24, "Metal Cap"),
    level(0x1d, 32, 25, "Wing Cap"),
    level(0x1e, 27, 26, "Bowser First Battle"),
    level(0x1f, 34, 27, "Rainbow Clouds"),
    level(0x21, 28, 28, "Bowser Second Battle"),
    level(0x22, 29, 29, "Bowser Third Battle"),
    level(0x24, 23, 30, "Tall Tall Mountain"),
];
