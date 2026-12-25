use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use serde_json::json;

use super::jsml::read_icon;
use super::{Arrangement, Course, DEFAULT_STARS_SHOWN, Group, Icons, Layout, LayoutError, SaveFormat, Side, StarData};
use crate::icon::Icon;

const SCHEMA: &str = "https://parallel-launcher.ca/layout/advanced-01/schema.json";
const MAX_ICON_TEXT: usize = 6828;
const CASTLE_STARS: u32 = 8;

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
    let mut layout = Layout {
        groups: groups.collect(),
        format: file.format,
        icons,
        stars_shown: DEFAULT_STARS_SHOWN,
        arrangement: Arrangement::ParallelLauncher,
    };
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
            let offset = if course.course_id == 0 { CASTLE_STARS } else { course.course_id + 11 };
            vec![StarData { offset, mask: course.star_mask as u8 }]
        }
    };
    Some(Course { label: course.name.unwrap_or_default(), data, ..Course::default() })
}

fn write_icon(icon: &Icon) -> String {
    let text = BASE64.encode(icon.to_png());
    if text.len() <= MAX_ICON_TEXT { text } else { BASE64.encode(icon.reduced().to_png()) }
}

pub(super) fn write(layout: &Layout) -> String {
    let course = |course: &Course| {
        let data: Vec<_> = course.data.iter().map(|d| json!({"offset": d.offset, "mask": d.mask})).collect();
        json!({"name": course.label, "data": data})
    };
    let group = |group: &Group| {
        let side = match group.side {
            Side::Left => "left",
            Side::Right => "right",
            Side::Top => "top",
            Side::Bottom => "bottom",
        };
        let courses: Vec<_> = group.courses.iter().map(course).collect();
        json!({"name": group.title.as_deref().unwrap_or_default(), "side": side, "courses": courses})
    };
    let file = json!({
        "$schema": SCHEMA,
        "format": layout.format,
        "groups": layout.groups.iter().map(group).collect::<Vec<_>>(),
        "collectedStarIcon": write_icon(&layout.icons.collected),
        "missingStarIcon": write_icon(&layout.icons.missing),
    });
    format!("{file:#}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::SaveType;

    #[test]
    fn everything_is_read_and_written_back() {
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
        assert_eq!(stars, [(1, 255), (12, 129), (50, 1), (13, 3)]);
        assert_eq!(layout.arrangement, Arrangement::ParallelLauncher);
        assert_eq!(Layout::parse(&layout.to_text()).unwrap(), layout);
    }

    #[test]
    fn basic_layouts_name_courses_instead_of_bytes() {
        let layout = Layout::parse(
            r#"{"$schema": "https://parallel-launcher.ca/layout/basic-01/schema.json", "skipFileSelect": false,
                "groups": [{"name": "", "side": "left", "courses": [
                    {"name": "OW", "courseId": 0, "starMask": 31},
                    {"name": "01", "courseId": 1, "starMask": 127},
                    {"name": "S3", "courseId": 25, "starMask": 1}
                ]}]}"#,
        )
        .unwrap();
        let stars: Vec<_> = layout.star_data().map(|s| (s.offset, s.mask)).collect();
        assert_eq!(stars, [(8, 31), (12, 127), (36, 1)]);
        assert_eq!(layout.arrangement, Arrangement::ParallelLauncher);
        assert_eq!(layout.format, SaveFormat::default());
        assert_eq!(layout.fitted().star_total(), layout.star_total());
        assert_eq!(Layout::parse(&layout.to_text()).unwrap(), layout);
    }

    #[test]
    fn written_icons_stay_within_the_limit() {
        let noise: Vec<u8> = (0..64u32 * 64 * 4).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png);
        image::ImageEncoder::write_image(encoder, &noise, 64, 64, image::ExtendedColorType::Rgba8).unwrap();
        assert!(BASE64.encode(&png).len() > MAX_ICON_TEXT);
        assert!(write_icon(&Icon::decode(&png).unwrap()).len() <= MAX_ICON_TEXT);
    }
}
