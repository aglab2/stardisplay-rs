mod advanced;
mod edit;
mod fit;
mod jsml;

use crate::icon::Icon;

pub use edit::Line;
pub use jsml::LayoutError;

const DEFAULT_STARS_SHOWN: u8 = 7;
const HOLLOW_EDGE: i32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub groups: Vec<Group>,
    pub format: SaveFormat,
    pub icons: Icons,
    pub stars_shown: u8,
    pub arrangement: Arrangement,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Arrangement {
    #[default]
    StarDisplay,
    ParallelLauncher,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icons {
    pub collected: Icon,
    pub missing: Icon,
    pub extra: Option<Icon>,
    pub hollow: bool,
}

impl Icons {
    pub fn new(collected: Icon, hollow: bool) -> Self {
        let missing = Self::make_missing(&collected, hollow);
        Self { collected, missing, extra: None, hollow }
    }

    fn make_missing(collected: &Icon, hollow: bool) -> Icon {
        let grey = collected.desaturated();
        if hollow { grey.hollowed(HOLLOW_EDGE) } else { grey }
    }

    pub fn extra(&self) -> &Icon {
        self.extra.as_ref().unwrap_or(&self.collected)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub(crate) const ALL: [Self; 4] = [Self::Top, Self::Left, Self::Right, Self::Bottom];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub title: Option<String>,
    pub side: Side,
    pub courses: Vec<Course>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Course {
    pub label: String,
    pub data: Vec<StarData>,
    pub highlight: StarData,
    pub extra_icon: bool,
}

impl Course {
    pub fn new(label: impl Into<String>, offset: u32, mask: u8) -> Self {
        Self { label: label.into(), data: vec![StarData { offset, mask }], ..Self::default() }
    }

    pub fn stars(&self) -> Option<StarData> {
        self.data.first().copied()
    }

    fn is_empty(&self) -> bool {
        self.label.is_empty() && self.data.iter().all(|d| d.mask == 0) && self.highlight.mask == 0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StarData {
    pub offset: u32,
    pub mask: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SaveFormat {
    pub save_type: SaveType,
    pub num_slots: u32,
    pub slots_start: u32,
    pub slot_size: u32,
    pub active_bit: u32,
    pub checksum_offset: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SaveType {
    #[default]
    #[serde(rename = "EEPROM")]
    Eeprom,
    #[serde(rename = "SRAM")]
    Sram,
    FlashRAM,
    MemPak,
    Multi,
}

impl Default for SaveFormat {
    fn default() -> Self {
        Self {
            save_type: SaveType::Eeprom,
            num_slots: 4,
            slots_start: 0,
            slot_size: 112,
            active_bit: 95,
            checksum_offset: Some(54),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    Title(&'a str),
    Course(&'a Course),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Star {
    pub byte: usize,
    pub bit: u8,
    pub column: u8,
}

impl Layout {
    pub fn parse(text: &str) -> Result<Self, LayoutError> {
        let mut layout = if text.contains("https://parallel-launcher.ca/layout/") {
            advanced::parse(text)?
        } else {
            jsml::parse(text)?
        };
        layout.trim();
        Ok(layout)
    }

    pub fn to_text(&self) -> String {
        match self.arrangement {
            Arrangement::StarDisplay => jsml::write(self),
            Arrangement::ParallelLauncher => advanced::write(self),
        }
    }

    pub(crate) fn grouped_rows(&self, side: Side) -> impl Iterator<Item = (&Group, Row<'_>)> {
        self.groups.iter().filter(move |group| group.side == side).flat_map(|group| {
            let title = group.title.as_deref().map(Row::Title);
            title.into_iter().chain(group.courses.iter().map(Row::Course)).map(move |row| (group, row))
        })
    }

    pub fn rows(&self, side: Side) -> impl Iterator<Item = Row<'_>> {
        self.grouped_rows(side).map(|(_, row)| row)
    }

    pub fn courses_mut(&mut self, side: Side) -> impl Iterator<Item = &mut Course> {
        self.groups.iter_mut().filter(move |group| group.side == side).flat_map(|group| &mut group.courses)
    }

    pub fn height(&self) -> usize {
        self.first_line(Side::Bottom) + self.rows(Side::Bottom).count()
    }

    pub(crate) fn first_line(&self, side: Side) -> usize {
        let count = |side| self.rows(side).count();
        match side {
            Side::Top => 0,
            Side::Left | Side::Right => count(Side::Top),
            Side::Bottom => count(Side::Top) + count(Side::Left).max(count(Side::Right)),
        }
    }

    pub fn star_data(&self) -> impl Iterator<Item = StarData> {
        self.groups.iter().flat_map(|group| &group.courses).flat_map(|course| course.data.iter().copied())
    }

    pub(crate) fn stars_of(&self, course: &Course) -> Vec<Star> {
        let shown = self.shown_mask();
        let stars = course.data.iter().enumerate().flat_map(|(byte, data)| {
            let bits = (0..8).filter(move |bit| data.mask & shown & 1 << bit != 0);
            bits.map(move |bit| Star { byte, bit, column: bit })
        });
        match self.arrangement {
            Arrangement::StarDisplay => stars.collect(),
            Arrangement::ParallelLauncher => {
                stars.enumerate().map(|(column, star)| Star { column: column as u8, ..star }).collect()
            }
        }
    }

    pub fn clicked(&self, course: &Course, column: Option<u8>) -> Vec<StarData> {
        let mut clicked: Vec<StarData> = Vec::new();
        for star in self.stars_of(course).iter().filter(|star| column.is_none_or(|column| star.column == column)) {
            let (offset, mask) = (course.data[star.byte].offset, 1 << star.bit);
            match clicked.iter_mut().find(|known| known.offset == offset) {
                Some(known) => known.mask |= mask,
                None => clicked.push(StarData { offset, mask }),
            }
        }
        clicked
    }

    pub fn shown_mask(&self) -> u8 {
        (1u32.wrapping_shl(self.stars_shown.min(8) as u32) - 1) as u8
    }

    pub fn star_total(&self) -> u32 {
        self.star_data().map(|stars| (stars.mask & self.shown_mask()).count_ones()).sum()
    }

    pub fn trim(&mut self) {
        for side in [Side::Left, Side::Right] {
            while let Some(index) = self.groups.iter().rposition(|group| group.side == side) {
                let group = &mut self.groups[index];
                while group.courses.pop_if(|course| course.is_empty()).is_some() {}
                if !group.courses.is_empty() || group.title.as_deref().is_some_and(|title| !title.is_empty()) {
                    break;
                }
                self.groups.remove(index);
            }
        }
    }
}

impl Default for Layout {
    fn default() -> Self {
        let group = |title: &str, side, courses| Group { title: Some(title.to_owned()), side, courses };
        let course = |label: &str, offset| Course::new(label, offset, 0xff);
        let with_item =
            |label: &str, offset, mask| Course { highlight: StarData { offset: 0x0b, mask }, ..course(label, offset) };
        Self {
            groups: vec![
                group("Main Courses", Side::Left, (1..=15).map(|n| course(&format!("{n:02}"), n + 11)).collect()),
                group(
                    "Bowser Courses",
                    Side::Right,
                    vec![with_item("B1", 27, 1 << 4 | 1 << 6), with_item("B2", 28, 1 << 5 | 1 << 7), course("B3", 29)],
                ),
                group(
                    "Cap Levels",
                    Side::Right,
                    vec![with_item("MC", 31, 1 << 2), with_item("WC", 32, 1 << 1), with_item("VC", 33, 1 << 3)],
                ),
                group("Slide", Side::Right, vec![course("Sl", 30)]),
                group("Overworld Stars", Side::Right, vec![course("OW", 8)]),
                group("Secret Stars", Side::Right, vec![course("S1", 34), course("S2", 35), course("S3", 36)]),
            ],
            format: SaveFormat::default(),
            icons: Icons::new(Icon::default(), false),
            stars_shown: DEFAULT_STARS_SHOWN,
            arrangement: Arrangement::StarDisplay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trimming_removes_blank_lines_only_from_the_end() {
        let text = |t: &str| Group { title: Some(t.into()), side: Side::Left, courses: vec![] };
        let mut layout = Layout { groups: vec![text(""), text("A"), text(""), text("")], ..Layout::default() };
        layout.groups[3].courses.push(Course::new("", 12, 0));
        layout.trim();
        assert_eq!(layout.rows(Side::Left).collect::<Vec<_>>(), [Row::Title(""), Row::Title("A")]);
        assert_eq!(layout.height(), 2);
    }
}
