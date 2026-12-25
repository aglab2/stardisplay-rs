use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};

use super::{Arrangement, Course, Group, Icons, Layout, Row, SaveFormat, Side, StarData};
use crate::icon::Icon;

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("the layout is not valid JSON: {0}")]
    Syntax(#[from] json5::Error),
    #[error("the layout has a line of unknown type {0}")]
    UnknownLine(i64),
    #[error("the layout shows {0} stars per row, but a row holds 1 to 8")]
    StarsShown(i64),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    course_description: Vec<Option<Line>>,
    secret_description: Vec<Option<Line>>,
    #[serde(default)]
    gold_star: Option<String>,
    #[serde(default)]
    dark_star: Option<String>,
    #[serde(default, skip_deserializing)]
    red_outline: Option<String>,
    #[serde(default, skip_deserializing)]
    green_outline: Option<String>,
    #[serde(default, skip_deserializing)]
    inverted_star: Option<String>,
    #[serde(default)]
    extra_star: Option<String>,
    #[serde(default, skip_deserializing)]
    star_amount: String,
    stars_shown: i64,
    #[serde(default)]
    use_empty_stars: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Line {
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    star_mask: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    highlight_star_mask: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    highlight_offset: Option<u32>,
    #[serde(rename = "Type")]
    kind: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    use_extra_icon: Option<bool>,
}

const STARS: i64 = 1;
const TEXT: i64 = 2;

pub(super) fn parse(text: &str) -> Result<Layout, LayoutError> {
    let file: File = json5::from_str(text.trim_start_matches('\u{feff}'))?;
    if !(1..=8).contains(&file.stars_shown) {
        return Err(LayoutError::StarsShown(file.stars_shown));
    }
    let mut groups = read_side(file.course_description, Side::Left)?;
    groups.extend(read_side(file.secret_description, Side::Right)?);

    let collected = read_icon(file.gold_star.as_deref()).unwrap_or_default();
    let mut icons = Icons::new(collected, file.use_empty_stars);
    if let Some(missing) = read_icon(file.dark_star.as_deref()) {
        icons.missing = missing;
    }
    icons.extra = read_icon(file.extra_star.as_deref());
    Ok(Layout {
        groups,
        format: SaveFormat::default(),
        icons,
        stars_shown: file.stars_shown as u8,
        arrangement: Arrangement::StarDisplay,
    })
}

fn read_side(lines: Vec<Option<Line>>, side: Side) -> Result<Vec<Group>, LayoutError> {
    let mut groups: Vec<Group> = Vec::new();
    for line in lines {
        let line = line.unwrap_or(Line { kind: TEXT, ..Line::default() });
        let text = line.text.unwrap_or_default();
        match line.kind {
            TEXT => groups.push(Group { title: Some(text), side, courses: Vec::new() }),
            STARS => {
                if groups.is_empty() {
                    groups.push(Group { title: None, side, courses: Vec::new() });
                }
                let group = groups.last_mut().expect("one was just added");
                group.courses.push(Course {
                    label: text,
                    data: vec![StarData {
                        offset: line.offset.unwrap_or_default(),
                        mask: line.star_mask.unwrap_or_default(),
                    }],
                    highlight: StarData {
                        offset: line.highlight_offset.unwrap_or_default(),
                        mask: line.highlight_star_mask.unwrap_or_default(),
                    },
                    extra_icon: line.use_extra_icon.unwrap_or_default(),
                });
            }
            other => return Err(LayoutError::UnknownLine(other)),
        }
    }
    Ok(groups)
}

pub(super) fn read_icon(text: Option<&str>) -> Option<Icon> {
    let text: String = text?.chars().filter(|c| !c.is_whitespace()).collect();
    Icon::decode(&BASE64.decode(text).ok()?).ok()
}

fn write_icon(icon: &Icon) -> Option<String> {
    Some(BASE64.encode(icon.to_png()))
}

pub(super) fn write(layout: &Layout) -> String {
    let side = |side| layout.rows(side).map(|row| Some(write_line(row))).collect();
    let file = File {
        course_description: side(Side::Left),
        secret_description: side(Side::Right),
        gold_star: write_icon(&layout.icons.collected),
        dark_star: write_icon(&layout.icons.missing),
        red_outline: None,
        green_outline: None,
        inverted_star: None,
        extra_star: layout.icons.extra.as_ref().and_then(write_icon),
        star_amount: layout.star_total().to_string(),
        stars_shown: layout.stars_shown as i64,
        use_empty_stars: layout.icons.hollow,
    };
    serde_json::to_string(&file).expect("plain data always serializes")
}

fn write_line(row: Row) -> Line {
    match row {
        Row::Title(text) => Line { text: Some(text.to_owned()), kind: TEXT, ..Line::default() },
        Row::Course(course) => {
            let stars = course.stars().unwrap_or_default();
            Line {
                text: Some(course.label.clone()),
                star_mask: Some(stars.mask),
                offset: Some(stars.offset),
                highlight_star_mask: Some(course.highlight.mask),
                highlight_offset: Some(course.highlight.offset),
                kind: STARS,
                use_extra_icon: Some(course.extra_icon),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAND_WRITTEN: &str = r#"// My Hack
        // layout by someone
        {
            "courseDescription":[
                {"text":"01","starMask":127,"offset":12,"Type":1},
                {"text":"Extras","Type":2},
                null,
                {"text":"X","starMask":3,"offset":13,"highlightStarMask":4,"highlightOffset":11,"Type":1,"useExtraIcon":true},
            ],
            "secretDescription":[],
            "starsShown":7,
        }"#;

    #[test]
    fn reads_hand_written_layouts() {
        let layout = Layout::parse(HAND_WRITTEN).unwrap();
        let titles: Vec<_> = layout.groups.iter().map(|g| (g.title.as_deref(), g.courses.len())).collect();
        assert_eq!(titles, [(None, 1), (Some("Extras"), 0), (Some(""), 1)]);
        assert_eq!(layout.star_total(), 9);
        assert_eq!(layout.icons.collected, Icon::default());
        let course = &layout.groups[2].courses[0];
        assert!(course.extra_icon);
        assert_eq!(course.highlight, StarData { offset: 11, mask: 4 });
    }

    #[test]
    fn writing_and_reading_back_changes_nothing() {
        for layout in [Layout::default(), Layout::parse(HAND_WRITTEN).unwrap()] {
            assert_eq!(Layout::parse(&layout.to_text()).unwrap(), layout);
        }
    }

    #[test]
    fn a_damaged_icon_falls_back_to_the_default() {
        let text = r#"{"courseDescription":[],"secretDescription":[],"goldStar":"AAAA","starsShown":7}"#;
        assert_eq!(Layout::parse(text).unwrap().icons.collected, Icon::default());
    }

    #[test]
    fn rejects_what_cannot_be_drawn() {
        let with = |shown: &str, lines: &str| {
            Layout::parse(&format!(r#"{{"courseDescription":[{lines}],"secretDescription":[],"starsShown":{shown}}}"#))
        };
        assert!(matches!(with("0", ""), Err(LayoutError::StarsShown(0))));
        assert!(matches!(with("7", r#"{"Type":3}"#), Err(LayoutError::UnknownLine(3))));
        assert!(matches!(Layout::parse("nonsense"), Err(LayoutError::Syntax(_))));
    }
}
