use serde::Deserialize;

use super::jsml::read_icon;
use super::{Course, DEFAULT_STARS_SHOWN, Group, Icons, Layout, LayoutError, SaveFormat, Side, StarData};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    #[serde(default)]
    format: SaveFormat,
    groups: Vec<FileGroup>,
    collected_star_icon: Option<String>,
    missing_star_icon: Option<String>,
}

#[derive(Deserialize)]
struct FileGroup {
    name: Option<String>,
    side: FileSide,
    courses: Vec<FileCourse>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum FileSide {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileCourse {
    name: Option<String>,
    data: Option<Vec<FileData>>,
    #[serde(default)]
    course_id: u32,
    #[serde(default)]
    star_mask: i64,
}

#[derive(Deserialize)]
struct FileData {
    offset: u32,
    mask: i64,
}

pub(super) fn parse(text: &str) -> Result<Layout, LayoutError> {
    let file: File = json5::from_str(text.trim_start_matches('\u{feff}'))?;
    let groups = file.groups.into_iter().map(|group| Group {
        title: Some(group.name.unwrap_or_default()),
        side: match group.side {
            FileSide::Left => Side::Left,
            FileSide::Right => Side::Right,
            FileSide::Top => Side::Top,
            FileSide::Bottom => Side::Bottom,
        },
        courses: group.courses.into_iter().filter_map(read_course).collect(),
    });

    let mut icons = Icons::new(read_icon(file.collected_star_icon.as_deref()).unwrap_or_default(), false);
    if let Some(missing) = read_icon(file.missing_star_icon.as_deref()) {
        icons.missing = missing;
    }
    let mut layout = Layout { groups: groups.collect(), format: file.format, icons, stars_shown: DEFAULT_STARS_SHOWN };
    if layout.star_data().any(|stars| stars.mask & 0x80 != 0) {
        layout.stars_shown = 8;
    }
    Ok(layout)
}

fn read_course(course: FileCourse) -> Option<Course> {
    let data = match course.data {
        Some(data) if data.is_empty() => return None,
        Some(data) => data.iter().map(|d| StarData { offset: d.offset, mask: d.mask as u8 }).collect(),
        None => {
            let offset = if course.course_id == 0 { 0 } else { course.course_id + 11 };
            vec![StarData { offset, mask: course.star_mask as u8 }]
        }
    };
    Some(Course { label: course.name.unwrap_or_default(), data, ..Course::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::SaveType;

    #[test]
    fn keeps_everything_but_draws_what_the_original_could() {
        let layout = Layout::parse(
            r#"{
                "$schema": "https://parallel-launcher.ca/layout/advanced-01/schema.json",
                "format": {"save_type": "SRAM", "num_slots": 2, "slots_start": 16, "slot_size": 200,
                           "active_bit": 1, "checksum_offset": null},
                "groups": [
                    {"name": "Top", "side": "top", "courses": [{"data": [{"offset": 1, "mask": 255}]}]},
                    {"name": "Main", "side": "left", "courses": [
                        {"name": "01", "data": [{"offset": 12, "mask": 129}, {"offset": 50, "mask": 1}]},
                        {"courseId": 2, "starMask": 3}
                    ]}
                ]
            }"#,
        )
        .unwrap();
        assert_eq!(layout.format.save_type, SaveType::Sram);
        assert_eq!(layout.format.checksum_offset, None);
        assert_eq!(layout.groups[0].side, Side::Top);
        assert_eq!(layout.groups[1].courses[0].data.len(), 2);
        assert_eq!(layout.stars_shown, 8);
        let stars: Vec<_> = layout.star_data().map(|s| (s.offset, s.mask)).collect();
        assert_eq!(stars, [(12, 129), (13, 3)]);
    }
}
