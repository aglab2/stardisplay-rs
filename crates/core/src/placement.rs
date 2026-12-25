use crate::layout::{Arrangement, Course, Group, Layout, Row, Side};
use crate::scene::{Align, FontMetrics, Rect, Window};

pub(crate) const BASE_WIDTH: f32 = 360.0;
pub(crate) const BASE_ROW: f32 = 23.0;
pub(crate) const BASE_STAR: f32 = 20.0;
const NO_LABEL: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub side: Side,
    pub line: usize,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed<'a> {
    pub place: Place,
    pub index: usize,
    pub row: Row<'a>,
    pub text: Rect,
    pub align: Align,
    pub stars_x: f32,
    area: Rect,
    columns: usize,
}

pub(crate) struct Placement<'a> {
    pub row: f32,
    pub star: f32,
    pub label_size: f32,
    pub caption_size: f32,
    pub rows: Vec<Placed<'a>>,
}

#[derive(Clone, Copy)]
struct Measure<'a> {
    layout: &'a Layout,
    font: FontMetrics,
    star: f32,
    label_size: f32,
}

impl<'a> Measure<'a> {
    fn new(layout: &'a Layout, font: FontMetrics, scale: f32) -> Self {
        let star = BASE_STAR * scale;
        Self { layout, font, star, label_size: font.size_to_fit(2.0, star) }
    }

    fn text(&self, text: &str) -> f32 {
        self.font.width(text, self.label_size)
    }

    fn labels(&self, group: &Group) -> f32 {
        let labels = group.courses.iter().map(|course| self.text(&course.label));
        labels.fold(NO_LABEL * self.star, f32::max)
    }

    fn course(&self, course: &Course) -> f32 {
        self.layout.stars_of(course).len() as f32 * self.star
    }

    fn side(&self, side: Side) -> f32 {
        let groups = self.layout.groups.iter().filter(|group| group.side == side);
        let widths = groups.map(|group| {
            let courses = group.courses.iter().map(|course| self.labels(group) + self.course(course));
            courses.fold(self.text(group.title.as_deref().unwrap_or_default()), f32::max)
        });
        widths.fold(0.0, f32::max)
    }

    fn whole(&self) -> f32 {
        let columns = self.side(Side::Left) + self.star + self.side(Side::Right);
        columns.max(self.side(Side::Top)).max(self.side(Side::Bottom))
    }
}

impl<'a> Placement<'a> {
    pub fn new(layout: &'a Layout, window: Window, font: FontMetrics, width: f32) -> Self {
        let columns = 7.0 / layout.stars_shown.max(1) as f32;
        match layout.arrangement {
            Arrangement::StarDisplay => Self::star_display(layout, window, font, width, columns),
            Arrangement::ParallelLauncher => Self::parallel_launcher(layout, window, font, width, columns),
        }
    }

    fn star_display(layout: &'a Layout, window: Window, font: FontMetrics, width: f32, columns: f32) -> Self {
        let scale = width / BASE_WIDTH * columns;
        let (row, star) = (BASE_ROW * scale, BASE_STAR * scale);
        let rows = window.view(layout).map(|(place, index, _, content)| {
            let x = if place.side == Side::Right { width / 2.0 } else { 0.0 };
            let y = place.line as f32 * row;
            let indent = if matches!(content, Row::Title(_)) { star / 2.0 } else { 0.0 };
            Placed {
                place,
                index,
                row: content,
                text: Rect { x: x + indent, y, w: (width - star) / 2.0, h: row },
                align: Align::Left,
                stars_x: x + star,
                area: Rect { x, y, w: width / 2.0, h: row },
                columns: layout.stars_shown as usize,
            }
        });
        Self {
            row,
            star,
            label_size: font.size_to_fit(2.0, star),
            caption_size: font.size_to_fit(27.0, (width - star) * columns),
            rows: rows.collect(),
        }
    }

    fn parallel_launcher(layout: &'a Layout, window: Window, font: FontMetrics, width: f32, columns: f32) -> Self {
        let needed = Measure::new(layout, font, 1.0).whole();
        let scale = width / needed.max(BASE_WIDTH / columns);
        let measure = Measure::new(layout, font, scale);
        let (row, star) = (BASE_ROW * scale, measure.star);
        let areas = Side::ALL.map(|side| {
            let w = measure.side(side);
            (side, if side == Side::Right { width - w } else { 0.0 }, w)
        });
        let rows = window.view(layout).map(|(place, index, group, content)| {
            let (_, x, w) = areas.into_iter().find(|(side, ..)| *side == place.side).expect("every side has an area");
            let y = place.line as f32 * row;
            let area = Rect { x, y, w, h: row };
            let stars_x = x + measure.labels(group);
            let (text, align, columns) = match content {
                Row::Title(_) => (area, Align::Center, 0),
                Row::Course(course) => {
                    let w = measure.text(&course.label);
                    (Rect { x: stars_x - w, y, w, h: row }, Align::Left, layout.stars_of(course).len())
                }
            };
            Placed { place, index, row: content, text, align, stars_x, area, columns }
        });
        Self {
            row,
            star,
            label_size: measure.label_size,
            caption_size: font.size_to_fit(27.0, (BASE_WIDTH - BASE_STAR) * scale),
            rows: rows.collect(),
        }
    }

    pub fn courses(&self) -> impl Iterator<Item = (Placed<'a>, &'a Course)> {
        self.rows.iter().filter_map(|placed| match placed.row {
            Row::Course(course) => Some((*placed, course)),
            Row::Title(_) => None,
        })
    }

    pub fn at(&self, x: f32, y: f32) -> Option<(Placed<'a>, Option<u8>)> {
        let placed = self.rows.iter().find(|placed| {
            let Rect { x: left, y: top, w, h } = placed.area;
            (left..left + w).contains(&x) && (top..top + h).contains(&y)
        })?;
        if x < placed.stars_x {
            return Some((*placed, None));
        }
        let column = ((x - placed.stars_x) / self.star) as usize;
        let on_title = placed.columns == 0;
        (on_title || column < placed.columns).then_some((*placed, (!on_title).then_some(column as u8)))
    }
}
