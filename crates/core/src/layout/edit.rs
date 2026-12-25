use super::{Course, Group, Icons, Layout, Row, Side, StarData};
use crate::icon::Icon;

const SIDES: [Side; 2] = [Side::Left, Side::Right];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Text(String),
    Course(Course),
}

impl From<Row<'_>> for Line {
    fn from(row: Row) -> Self {
        match row {
            Row::Title(text) => Self::Text(text.to_owned()),
            Row::Course(course) => Self::Course(course.clone()),
        }
    }
}

impl Layout {
    fn lines(&self, side: Side) -> Vec<Line> {
        self.rows(side).map(Line::from).collect()
    }

    fn set_lines(&mut self, side: Side, lines: Vec<Line>) {
        let start = self.groups.iter().position(|group| group.side == side).unwrap_or(self.groups.len());
        self.groups.retain(|group| group.side != side);
        let mut groups: Vec<Group> = Vec::new();
        for line in lines {
            match line {
                Line::Text(text) => groups.push(Group { title: Some(text), side, courses: Vec::new() }),
                Line::Course(course) => {
                    if groups.is_empty() {
                        groups.push(Group { title: None, side, courses: Vec::new() });
                    }
                    groups.last_mut().expect("one was just added").courses.push(course);
                }
            }
        }
        self.groups.splice(start..start, groups);
    }

    pub fn line(&self, side: Side, row: usize) -> Option<Line> {
        self.rows(side).nth(row).map(Line::from)
    }

    pub fn set_line(&mut self, side: Side, row: usize, line: Line) {
        let mut lines = self.lines(side);
        if let Some(old) = lines.get_mut(row) {
            *old = line;
            self.set_lines(side, lines);
        }
    }

    pub fn prepare_for_edit(&mut self) {
        self.trim();
        let height = self.height() + 1;
        for side in SIDES {
            let mut lines = self.lines(side);
            lines.resize(height, Line::Text(String::new()));
            self.set_lines(side, lines);
        }
    }

    pub fn toggle_star(&mut self, side: Side, row: usize, column: u8) {
        let Some(Line::Course(mut course)) = self.line(side, row) else { return };
        if course.data.is_empty() {
            course.data.push(StarData::default());
        }
        course.data[0].mask ^= 1 << column;
        self.set_line(side, row, Line::Course(course));
    }
}

impl Icons {
    // As in C#, a new icon also ends the hollow style and the separate extra star
    pub fn replaced(icon: &Icon) -> Self {
        Self::new(icon.reduced(), false)
    }

    // As in C#, this ends the hollow style too
    pub fn with_extra(&self, icon: &Icon) -> Self {
        Self { extra: Some(icon.reduced()), ..Self::new(self.collected.clone(), false) }
    }

    pub fn recolored(&self, hue: f64) -> Self {
        let collected = self.collected.with_hue(hue);
        let missing = Self::make_missing(&collected, self.hollow);
        Self { collected, missing, extra: self.extra.clone(), hollow: self.hollow }
    }

    pub fn saturated(&self) -> Self {
        Self { collected: self.collected.saturated(), ..self.clone() }
    }

    pub fn with_hollow(&self, hollow: bool) -> Self {
        Self { missing: Self::make_missing(&self.collected, hollow), hollow, ..self.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_adds_one_blank_line_to_both_sides() {
        let mut layout = Layout::default();
        let height = layout.height();
        layout.prepare_for_edit();
        layout.prepare_for_edit();
        assert_eq!(layout.rows(Side::Left).count(), height + 1);
        assert_eq!(layout.rows(Side::Right).count(), height + 1);
        assert_eq!(layout.line(Side::Left, height), Some(Line::Text(String::new())));
        layout.trim();
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn lines_can_change_their_kind() {
        let mut layout = Layout::default();
        let course = Line::Course(Course::new("New", 9, 3));
        layout.set_line(Side::Left, 0, course.clone());
        layout.set_line(Side::Left, 2, Line::Text("Middle".into()));
        assert_eq!(layout.line(Side::Left, 0), Some(course));
        assert_eq!(layout.line(Side::Left, 2), Some(Line::Text("Middle".into())));
        assert_eq!(layout.rows(Side::Left).count(), 16);
        assert_eq!(layout.rows(Side::Right).count(), Layout::default().rows(Side::Right).count());
        assert_eq!(Layout::parse(&layout.to_jsml()).unwrap(), layout);
    }

    #[test]
    fn lines_past_the_end_are_ignored() {
        let mut layout = Layout::default();
        layout.set_line(Side::Left, 500, Line::Text("x".into()));
        layout.toggle_star(Side::Left, 500, 0);
        layout.toggle_star(Side::Left, 0, 0);
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn stars_are_toggled() {
        let mut layout = Layout::default();
        layout.toggle_star(Side::Left, 1, 2);
        let Some(Line::Course(course)) = layout.line(Side::Left, 1) else { panic!() };
        assert_eq!(course.stars().unwrap().mask, !(1 << 2));
        layout.toggle_star(Side::Left, 1, 2);
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn icon_changes_follow_the_original() {
        let hollow = Icons::new(Icon::default(), true);
        let extra = hollow.with_extra(&Icon::default());
        assert!(!extra.hollow && extra.extra.is_some());
        assert_eq!(Icons::replaced(&Icon::default()).extra, None);
        assert_eq!(hollow.with_hollow(false).with_hollow(true), hollow);
        let recolored = hollow.recolored(0.6);
        assert!(recolored.hollow);
        assert_ne!(recolored.collected, hollow.collected);
        assert_eq!(Icons::replaced(&Icon::from_rgba16(&[0xff; 512])).collected.width(), 20);
    }
}
