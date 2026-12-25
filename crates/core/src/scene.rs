use crate::layout::{Course, Layout, Row, Side};
use crate::levels;
use crate::save::SaveFile;
use crate::snapshot::{Collectables, Progress};

const BASE_WIDTH: f32 = 360.0;
const BASE_ROW: f32 = 23.0;
const BASE_STAR: f32 = 20.0;
const BOTTOM_MARGIN: f32 = 10.0;
const INTRO_ROWS: f32 = 20.0;
const COLLECTABLES_WIDTH: u32 = 30;
const COLLECTABLES_PER_LINE: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sprite {
    MissingStar,
    CollectedStar,
    ExtraStar,
    OtherPlayerStar,
    Outline,
    RedCoin,
    MissingRedCoin,
    Secret,
    MissingSecret,
    PanelOn,
    PanelOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    White,
    Green,
    LightGreen,
    IndianRed,
    LightBlue,
    Gold,
    DarkGoldenrod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    TopLeft,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Background,
    Sprite { sprite: Sprite, rect: Rect },
    Text { text: String, rect: Rect, align: Align, size: f32, color: Color },
    TextFrame { text: String, x: f32, y: f32, inset: f32, size: f32, color: Color },
    Fill { rect: Rect, color: Color },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub show_last_star: bool,
    pub highlight_labels: bool,
    pub show_caption: bool,
    pub caption: String,
    pub show_star_count: bool,
    pub show_collectables: bool,
    pub compact_collectables: bool,
    pub only_collectables: bool,
    pub max_rows: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            show_last_star: true,
            highlight_labels: true,
            show_caption: true,
            caption: "Stars Collected".to_owned(),
            show_star_count: true,
            show_collectables: true,
            compact_collectables: false,
            only_collectables: false,
            max_rows: 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub advance: f32,
    pub line_height: f32,
}

impl FontMetrics {
    const PADDING: f32 = 1.0 / 3.0;
    const MAX_SIZE: f32 = 160.0 / 3.0;

    fn size_to_fit(&self, chars: f32, width: f32) -> f32 {
        (width / (chars * self.advance + Self::PADDING)).min(Self::MAX_SIZE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub first_row: usize,
    pub rows: usize,
}

impl Window {
    fn view<'a>(self, layout: &'a Layout, side: Side) -> impl Iterator<Item = (usize, Row<'a>)> {
        layout.rows(side).skip(self.first_row).take(self.rows).enumerate()
    }

    fn courses(self, layout: &Layout) -> impl Iterator<Item = (Place, &Course)> {
        [Side::Left, Side::Right].into_iter().flat_map(move |side| {
            self.view(layout, side).filter_map(move |(line, row)| match row {
                Row::Course(course) => Some((Place { right: side == Side::Right, line }, course)),
                Row::Title(_) => None,
            })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    right: bool,
    line: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastStar {
    previous: Option<SaveFile>,
    last: Option<(Place, u8)>,
}

impl LastStar {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, layout: &Layout, window: Window, save: &SaveFile) {
        if let Some(previous) = &self.previous {
            for (place, course) in window.courses(layout) {
                let Some(stars) = course.stars() else { continue };
                let (old, new) = (previous.byte(stars.offset), save.byte(stars.offset));
                if old != new {
                    self.last = Some((place, new & !old & stars.mask));
                }
            }
        }
        self.previous = Some(save.clone());
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Intro {
    pub emulator: bool,
    pub hack: bool,
    pub ready: bool,
}

impl Intro {
    pub fn scene(self, font: FontMetrics, width: f32) -> Scene {
        let scale = width / BASE_WIDTH;
        let (row, star) = (BASE_ROW * scale, BASE_STAR * scale);
        let size = font.size_to_fit(27.0, width - star);
        let title = Item::Text {
            text: "Welcome to Star Display!".to_owned(),
            rect: Rect { x: 0.0, y: 0.0, w: width, h: row * 2.5 },
            align: Align::Center,
            size,
            color: Color::White,
        };
        let steps = [
            ("1) Run Emulator", self.emulator),
            ("2) Load your hack", self.hack),
            ("3) Let Star Display init", self.ready),
            ("4) Enjoy!", self.emulator && self.hack && self.ready),
        ];
        let steps = steps.into_iter().zip(1..).map(|((text, done), step)| Item::Text {
            text: text.to_owned(),
            rect: Rect { x: star, y: row * 3.0 * step as f32, w: width - star, h: row * 2.0 },
            align: Align::Left,
            size,
            color: if done { Color::Green } else { Color::White },
        });
        let height = (INTRO_ROWS * row).floor();
        Scene { width, height, items: std::iter::once(title).chain(steps).collect() }
    }
}

#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub layout: &'a Layout,
    pub save: &'a SaveFile,
    pub others: Option<&'a [u8]>,
    pub collectables: Collectables,
    pub level: Option<u8>,
    pub last_star: &'a LastStar,
    pub first_row: usize,
    pub options: &'a Options,
    pub font: FontMetrics,
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub side: Side,
    pub row: usize,
    pub star: Option<u8>,
}

pub fn hit(layout: &Layout, window: Window, width: f32, x: f32, y: f32) -> Option<Hit> {
    if !(0.0..width).contains(&x) || y < 0.0 {
        return None;
    }
    let scale = width / BASE_WIDTH * 7.0 / layout.stars_shown.max(1) as f32;
    let line = (y / (BASE_ROW * scale)) as usize;
    let right = x >= width / 2.0;
    let column = ((x - if right { width / 2.0 } else { 0.0 }) / (BASE_STAR * scale)) as u8;
    let row = window.first_row + line;
    let side = if right { Side::Right } else { Side::Left };
    let inside = line < window.rows && row < layout.height() && column <= layout.stars_shown;
    inside.then_some(Hit { side, row, star: column.checked_sub(1) })
}

pub fn build(input: &Input) -> Scene {
    let mut painter = Painter::new(input);
    let lines =
        if input.options.only_collectables { painter.only_collectables(input.collectables) } else { painter.display() };
    let height = (lines as f32 * painter.row).floor() + BOTTOM_MARGIN;
    Scene { width: input.width, height, items: painter.items }
}

struct Painter<'a> {
    input: &'a Input<'a>,
    window: Window,
    row: f32,
    star: f32,
    gap: f32,
    label_size: f32,
    count_size: f32,
    caption_size: f32,
    items: Vec<Item>,
}

impl<'a> Painter<'a> {
    fn new(input: &'a Input<'a>) -> Self {
        let columns = 7.0 / input.layout.stars_shown.max(1) as f32;
        let scale = input.width / BASE_WIDTH * columns;
        let (row, star) = (BASE_ROW * scale, BASE_STAR * scale);
        Self {
            input,
            window: Window { first_row: input.first_row, rows: input.options.max_rows },
            row,
            star,
            gap: (row - star) / 4.0,
            label_size: input.font.size_to_fit(2.0, star),
            count_size: (star / input.font.line_height).min(FontMetrics::MAX_SIZE),
            caption_size: input.font.size_to_fit(27.0, (input.width - star) * columns),
            items: Vec::new(),
        }
    }

    fn side_x(&self, place: Place) -> f32 {
        if place.right { self.input.width / 2.0 } else { 0.0 }
    }

    fn label_rect(&self, place: Place) -> Rect {
        Rect {
            x: self.side_x(place),
            y: place.line as f32 * self.row,
            w: (self.input.width - self.star) / 2.0,
            h: self.row,
        }
    }

    fn sprite(&mut self, sprite: Sprite, x: f32, y: f32) {
        self.items.push(Item::Sprite { sprite, rect: Rect { x, y, w: self.star, h: self.star } });
    }

    fn text(&mut self, text: impl Into<String>, rect: Rect, align: Align, size: f32, color: Color) {
        self.items.push(Item::Text { text: text.into(), rect, align, size, color });
    }

    fn stars(&mut self, sprite: Sprite, place: Place, bits: u8, gap: f32) {
        for column in (0..8).filter(|column| bits & self.input.layout.shown_mask() & 1 << column != 0) {
            let x = self.side_x(place) + (column + 1) as f32 * self.star;
            self.sprite(sprite, x, place.line as f32 * self.row + gap);
        }
    }

    fn display(&mut self) -> usize {
        let Input { layout, save, options, .. } = *self.input;
        let window = self.window;
        self.current_course();
        self.items.push(Item::Background);

        for side in [Side::Left, Side::Right] {
            for (line, row) in window.view(layout, side) {
                self.base_row(Place { right: side == Side::Right, line }, row);
            }
        }
        if options.highlight_labels {
            for (place, course) in window.courses(layout) {
                if save.collected(course.highlight) != 0 {
                    self.text(&course.label, self.label_rect(place), Align::Left, self.label_size, Color::LightGreen);
                }
            }
        }
        if options.show_last_star
            && let Some((place, bits)) = self.input.last_star.last
        {
            self.stars(Sprite::Outline, place, bits, 0.0);
        }
        for (place, course) in window.courses(layout) {
            let sprite = if course.extra_icon { Sprite::ExtraStar } else { Sprite::CollectedStar };
            self.stars(sprite, place, save.collected(course.stars().unwrap_or_default()), self.gap);
        }
        if let Some(others) = self.input.others {
            for (place, course) in window.courses(layout) {
                let stars = course.stars().unwrap_or_default();
                let theirs = others.get(stars.offset as usize).copied().unwrap_or(0);
                self.stars(Sprite::OtherPlayerStar, place, theirs & stars.mask, self.gap);
            }
        }

        let mut line = layout.height().saturating_sub(window.first_row).min(window.rows);
        if options.show_caption {
            self.caption(line, options.caption.clone());
            line += 1;
        }
        if options.show_star_count {
            self.caption(line, format!("{:>3}/{:<3}", save.star_count(layout), layout.star_total()));
            line += 1;
        }
        if options.show_collectables {
            self.collectables(line);
            line += 2;
        }
        line
    }

    fn base_row(&mut self, place: Place, row: Row) {
        let mut rect = self.label_rect(place);
        match row {
            Row::Title(title) => {
                rect.x += self.star / 2.0;
                self.text(title, rect, Align::Left, self.label_size, Color::White);
            }
            Row::Course(course) => {
                self.text(&course.label, rect, Align::Left, self.label_size, Color::White);
                self.stars(Sprite::MissingStar, place, course.stars().unwrap_or_default().mask, self.gap);
            }
        }
    }

    fn caption(&mut self, line: usize, text: String) {
        let rect = Rect { x: 0.0, y: line as f32 * self.row, w: self.input.width, h: self.row };
        self.text(text, rect, Align::Center, self.caption_size, Color::White);
    }

    fn current_course(&mut self) {
        let Some(level) = self.input.level.and_then(levels::by_id) else { return };
        let mut courses = self.window.courses(self.input.layout);
        let here = courses.find(|(_, course)| course.stars().is_some_and(|s| s.offset == level.save_offset));
        let Some((place, course)) = here else { return };
        let Rect { x, y, .. } = self.label_rect(place);
        self.items.push(if course.label.is_empty() {
            let size = self.star / 5.0;
            let rect = Rect { x: x + self.star * 0.4, y: y + self.row * 0.4, w: size, h: size };
            Item::Fill { rect, color: Color::Gold }
        } else {
            Item::TextFrame {
                text: course.label.clone(),
                x: x + self.gap,
                y: y + 4.0 * self.gap,
                inset: 2.0 * self.gap,
                size: self.label_size,
                color: Color::DarkGoldenrod,
            }
        });
    }

    fn collectables(&mut self, line: usize) {
        let Collectables { red_coins, secrets, panels } = self.input.collectables;
        let y = line as f32 * self.row + self.row / 2.0;
        let half = self.star / 2.0;

        if self.input.options.compact_collectables {
            if red_coins.total != 0 {
                self.counter(RED_COIN, red_coins, self.star, y);
            }
            if secrets.total != 0 {
                self.secrets_counter(secrets, y);
            }
            return;
        }

        let fit = CollectablesFit::new(red_coins.total, secrets.total, panels.total);
        let mut offset = 2;
        if fit.red_coins {
            self.icons(RED_COIN, red_coins, |i| (i + 1) as f32 * 2.0 * half, y);
            offset += if red_coins.total == 0 { 0 } else { red_coins.total * 2 + 2 };
        } else {
            self.counter(RED_COIN, red_coins, self.star, y);
            offset += counter_text(red_coins).len() as u32 + 4;
        }
        if fit.exact {
            offset -= 1;
        }
        if fit.panels {
            for i in 0..panels.current.max(panels.total) {
                let sprite = if i < panels.current { Sprite::PanelOn } else { Sprite::PanelOff };
                let x = i as f32 * self.star + half * offset as f32;
                let rect = Rect { x: x + 1.0, y: y + 1.0, w: self.star - 2.0, h: self.star - 2.0 };
                self.items.push(Item::Sprite { sprite, rect });
            }
        } else {
            self.counter(PANEL, panels, half * offset as f32, y);
        }
        if fit.secrets {
            self.icons(SECRET, secrets, |i| half * COLLECTABLES_WIDTH as f32 - i as f32 * 2.0 * half, y);
        } else {
            self.secrets_counter(secrets, y);
        }
    }

    fn icons(&mut self, kind: Kind, progress: Progress, x: impl Fn(u32) -> f32, y: f32) {
        for i in 0..progress.current.max(progress.total) {
            let sprite = if i < progress.current { kind.collected } else { kind.missing };
            self.sprite(sprite, x(i), y);
        }
    }

    fn counter(&mut self, kind: Kind, progress: Progress, x: f32, y: f32) {
        self.sprite(kind.counter, x, y);
        let rect = Rect { x: x + self.star, y, w: self.input.width, h: self.star };
        self.text(counter_text(progress), rect, Align::TopLeft, self.count_size, kind.color);
    }

    fn secrets_counter(&mut self, progress: Progress, y: f32) {
        let end = COLLECTABLES_WIDTH as f32 - counter_text(progress).len() as f32;
        self.counter(SECRET, progress, self.star / 2.0 * end, y);
    }

    fn only_collectables(&mut self, collectables: Collectables) -> usize {
        let star = self.star;
        let mut height = 0;
        let sides = [(RED_COIN, collectables.red_coins, 0.0), (SECRET, collectables.secrets, self.input.width / 2.0)];
        for (kind, progress, side) in sides {
            self.counter(kind, progress, side + star, star / 2.0);
            let lines = progress.total.div_ceil(COLLECTABLES_PER_LINE);
            for line in 0..lines {
                let before = line * COLLECTABLES_PER_LINE;
                let here = Progress {
                    current: progress.current.saturating_sub(before).min(COLLECTABLES_PER_LINE),
                    total: (progress.total - before).min(COLLECTABLES_PER_LINE),
                };
                let y = (line + 1) as f32 * self.row + star / 2.0;
                self.icons(kind, here, |i| side + star + i as f32 * star, y);
            }
            height = height.max(lines as usize + 1);
        }
        height + 1
    }
}

#[derive(Clone, Copy)]
struct Kind {
    collected: Sprite,
    missing: Sprite,
    counter: Sprite,
    color: Color,
}

const RED_COIN: Kind = Kind {
    collected: Sprite::RedCoin,
    missing: Sprite::MissingRedCoin,
    counter: Sprite::RedCoin,
    color: Color::IndianRed,
};
const SECRET: Kind = Kind {
    collected: Sprite::Secret,
    missing: Sprite::MissingSecret,
    counter: Sprite::Secret,
    color: Color::LightBlue,
};
const PANEL: Kind =
    Kind { collected: Sprite::PanelOn, missing: Sprite::PanelOff, counter: Sprite::PanelOff, color: Color::LightGreen };

fn counter_text(progress: Progress) -> String {
    format!("{}/{}", progress.current, progress.total)
}

#[derive(Debug, PartialEq, Eq)]
struct CollectablesFit {
    red_coins: bool,
    secrets: bool,
    panels: bool,
    exact: bool,
}

impl CollectablesFit {
    fn new(red_coins: u32, secrets: u32, panels: u32) -> Self {
        let text = |n: u32| if n <= 2 { 100 } else { n.to_string().len() as i64 * 2 + 3 };
        let icons = |n: u32| n as i64 * 2;
        let width = |n: u32, as_icons: bool| if as_icons { icons(n) } else { text(n) };
        // Red coins are missing from this check in the original too
        let space =
            if panels == 0 && secrets == 0 { 0 } else { (red_coins != 0) as i64 * 2 + (secrets != 0) as i64 * 2 - 2 };

        let mut best = (i64::MIN, 0);
        for choice in 0..8 {
            let mut size = width(secrets, choice & 1 != 0)
                + width(red_coins, choice & 2 != 0)
                + width(panels, choice & 4 != 0)
                + space;
            if size > COLLECTABLES_WIDTH as i64 {
                size = -1;
            }
            if size > best.0 {
                best = (size, choice);
            }
        }
        let (size, choice) = best;
        Self {
            red_coins: choice & 2 != 0,
            secrets: choice & 1 != 0,
            panels: choice & 4 != 0,
            exact: size == COLLECTABLES_WIDTH as i64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::StarData;

    const FONT: FontMetrics = FontMetrics { advance: 0.6, line_height: 1.13 };
    const WINDOW: Window = Window { first_row: 0, rows: 30 };

    fn input() -> Input<'static> {
        fn leak<T>(value: T) -> &'static T {
            Box::leak(Box::new(value))
        }
        Input {
            layout: leak(Layout::default()),
            save: leak(SaveFile::empty(0x70)),
            others: None,
            collectables: Collectables::default(),
            level: None,
            last_star: leak(LastStar::default()),
            first_row: 0,
            options: leak(Options::default()),
            font: FONT,
            width: 360.0,
        }
    }

    fn sprites(scene: &Scene, wanted: Sprite) -> Vec<(f32, f32)> {
        let items = scene.items.iter().filter_map(|item| match item {
            Item::Sprite { sprite, rect } if *sprite == wanted => Some((rect.x, rect.y)),
            _ => None,
        });
        items.collect()
    }

    fn texts(scene: &Scene) -> Vec<&str> {
        let items = scene.items.iter().filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        });
        items.collect()
    }

    fn collected(offset: u32, bits: u8) -> SaveFile {
        let mut save = SaveFile::empty(0x70);
        save.toggle(offset, bits);
        save
    }

    #[test]
    fn every_drawn_star_is_hit_where_it_is_drawn() {
        for (stars_shown, width, first_row) in [(7, 360.0, 0), (8, 500.0, 3), (5, 200.0, 1)] {
            let layout = Layout { stars_shown, ..Layout::default() };
            let window = Window { first_row, rows: 10 };
            let options = Options { max_rows: 10, ..Options::default() };
            let scene = build(&Input { layout: &layout, first_row, options: &options, width, ..input() });
            let mut found = Vec::new();
            for item in &scene.items {
                if let Item::Sprite { sprite: Sprite::MissingStar, rect } = item {
                    let hit = hit(&layout, window, width, rect.x + rect.w / 2.0, rect.y + rect.h / 2.0).unwrap();
                    found.push((hit.side == Side::Right, hit.row, hit.star.unwrap()));
                }
            }
            let mut expected = Vec::new();
            for side in [Side::Left, Side::Right] {
                for (row, line) in layout.rows(side).enumerate().skip(first_row).take(10) {
                    if let Row::Course(_) = line {
                        expected.extend((0..stars_shown).map(|star| (side == Side::Right, row, star)));
                    }
                }
            }
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn labels_and_empty_space_are_told_apart() {
        let layout = Layout::default();
        let at = |x, y| hit(&layout, WINDOW, 360.0, x, y);
        assert_eq!(at(5.0, 30.0), Some(Hit { side: Side::Left, row: 1, star: None }));
        assert_eq!(at(185.0, 30.0), Some(Hit { side: Side::Right, row: 1, star: None }));
        assert_eq!(at(170.0, 30.0), None, "past the last star");
        assert_eq!(at(5.0, 16.5 * 23.0), None, "the caption");
        assert_eq!(at(-1.0, 5.0), None);
    }

    #[test]
    fn the_intro_turns_finished_steps_green() {
        let green = |intro: Intro| {
            let items = intro.scene(FONT, 360.0).items.into_iter().filter_map(|item| match item {
                Item::Text { text, color: Color::Green, .. } => text.chars().next(),
                _ => None,
            });
            items.collect::<String>()
        };
        assert_eq!(green(Intro::default()), "");
        assert_eq!(green(Intro { emulator: true, ..Intro::default() }), "1");
        assert_eq!(green(Intro { emulator: true, hack: true, ready: false }), "12");
        assert_eq!(green(Intro { emulator: true, hack: true, ready: true }), "1234");
    }

    #[test]
    fn an_empty_file_shows_every_star_as_missing() {
        let scene = build(&input());
        assert_eq!(sprites(&scene, Sprite::MissingStar).len(), 182);
        assert_eq!(sprites(&scene, Sprite::CollectedStar), []);
        assert!(texts(&scene).contains(&"  0/182"));
        assert_eq!(scene.height, 20.0 * 23.0 + 10.0);
    }

    #[test]
    fn collected_stars_are_placed_by_course_and_bit() {
        let save = collected(12, 0b100);
        let scene = build(&Input { save: &save, ..input() });
        assert_eq!(sprites(&scene, Sprite::CollectedStar), [(60.0, 23.75)]);
        assert!(texts(&scene).contains(&"  1/182"));
    }

    #[test]
    fn labels_light_up_with_the_item_they_give() {
        let save = collected(0x0b, 1 << 2);
        let scene = build(&Input { save: &save, ..input() });
        let green = scene.items.iter().filter_map(|item| match item {
            Item::Text { text, color: Color::LightGreen, .. } => Some(text.as_str()),
            _ => None,
        });
        assert_eq!(green.collect::<Vec<_>>(), ["MC"]);
    }

    #[test]
    fn marks_the_course_the_player_is_in() {
        let scene = build(&Input { level: Some(0x18), ..input() });
        assert!(matches!(&scene.items[0], Item::TextFrame { text, .. } if text == "02"));
        assert_eq!(build(&Input { level: Some(0x7f), ..input() }).items[0], Item::Background);
    }

    #[test]
    fn scrolling_moves_rows_up() {
        let save = collected(26, 1);
        let scene = build(&Input { save: &save, first_row: 10, ..input() });
        assert_eq!(sprites(&scene, Sprite::CollectedStar), [(20.0, 5.0 * 23.0 + 0.75)]);
        assert_eq!(scene.height, 10.0 * 23.0 + 10.0);
    }

    #[test]
    fn the_last_star_is_outlined_once_it_is_new() {
        let layout = Layout::default();
        let mut last = LastStar::default();
        last.update(&layout, WINDOW, &collected(12, 1));
        assert_eq!(last.last, None, "stars already there at the start are not new");
        last.update(&layout, WINDOW, &collected(12, 0b11));
        last.update(&layout, WINDOW, &collected(12, 0b11));
        let scene = build(&Input { last_star: &last, ..input() });
        assert_eq!(sprites(&scene, Sprite::Outline), [(40.0, 23.0)]);
        last.reset();
        assert_eq!(sprites(&build(&Input { last_star: &last, ..input() }), Sprite::Outline), []);
    }

    #[test]
    fn other_players_stars_are_separate() {
        let others = collected(12, 1);
        let scene = build(&Input { others: Some(others.bytes()), ..input() });
        assert_eq!(sprites(&scene, Sprite::OtherPlayerStar).len(), 1);
        assert_eq!(sprites(&scene, Sprite::CollectedStar), []);
    }

    #[test]
    fn only_shown_columns_count() {
        let mut layout = Layout::default();
        layout.groups.truncate(1);
        layout.groups[0].courses = vec![Course::new("A", 12, 0xff)];
        let save = collected(12, 0x80);
        assert_eq!((save.star_count(&layout), layout.star_total()), (0, 7));
        layout.stars_shown = 8;
        assert_eq!((save.star_count(&layout), layout.star_total()), (1, 8));
        let scene = build(&Input { layout: &layout, save: &save, ..input() });
        assert_eq!(sprites(&scene, Sprite::MissingStar).len(), 8);
    }

    #[test]
    fn stars_outside_the_mask_are_not_drawn() {
        let mut layout = Layout::default();
        layout.groups[0].courses[0].data = vec![StarData { offset: 12, mask: 1 }];
        let save = collected(12, 0xff);
        let scene = build(&Input { layout: &layout, save: &save, ..input() });
        assert_eq!(sprites(&scene, Sprite::CollectedStar).len(), 1);
    }

    fn progress(current: u32, total: u32) -> Progress {
        Progress { current, total }
    }

    #[test]
    fn collectables_are_icons_while_they_fit() {
        let red_coins = progress(3, 8);
        let scene = build(&Input { collectables: Collectables { red_coins, ..Default::default() }, ..input() });
        let y = 18.0 * 23.0 + 11.5;
        assert_eq!(sprites(&scene, Sprite::RedCoin), [(20.0, y), (40.0, y), (60.0, y)]);
        assert_eq!(sprites(&scene, Sprite::MissingRedCoin).len(), 5);

        let all = Collectables { red_coins, secrets: progress(1, 5), panels: progress(2, 12) };
        let scene = build(&Input { collectables: all, ..input() });
        assert!(texts(&scene).contains(&"2/12"));
    }

    #[test]
    fn fit_prefers_the_fullest_line() {
        let fit = |r, s, p| {
            let fit = CollectablesFit::new(r, s, p);
            (fit.red_coins, fit.secrets, fit.panels, fit.exact)
        };
        assert_eq!(fit(0, 0, 0), (true, true, true, false));
        assert_eq!(fit(8, 6, 0), (true, true, true, true));
        assert_eq!(fit(8, 5, 0), (true, true, true, false));
        assert_eq!(fit(100, 100, 100), (false, false, false, false));
    }

    #[test]
    fn showing_only_collectables_wraps_them() {
        let options = Options { only_collectables: true, ..Options::default() };
        let red_coins = progress(9, 12);
        let scene = build(&Input {
            options: &options,
            collectables: Collectables { red_coins, ..Default::default() },
            ..input()
        });
        assert_eq!(sprites(&scene, Sprite::MissingStar), []);
        assert_eq!(sprites(&scene, Sprite::RedCoin).len(), 1 + 9);
        assert_eq!(sprites(&scene, Sprite::MissingRedCoin).len(), 3);
        assert_eq!(scene.height, 4.0 * 23.0 + 10.0);
    }
}
