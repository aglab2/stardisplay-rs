use super::{Arrangement, Course, Group, Layout, Side};

const LABEL_CHARS: usize = 2;

impl Layout {
    pub fn fitted(&self) -> Self {
        if self.arrangement == Arrangement::StarDisplay {
            return self.clone();
        }
        let mut groups = Vec::new();
        for (from, to) in
            [(Side::Top, Side::Left), (Side::Left, Side::Left), (Side::Bottom, Side::Left), (Side::Right, Side::Right)]
        {
            for group in self.groups.iter().filter(|group| group.side == from) {
                groups.push(Group { title: group.title.clone(), side: to, courses: Vec::new() });
                for course in &group.courses {
                    fit_course(course, to, &mut groups);
                }
            }
        }
        Self { groups, arrangement: Arrangement::StarDisplay, ..self.clone() }
    }
}

fn fit_course(course: &Course, side: Side, groups: &mut Vec<Group>) {
    let mut label = course.label.clone();
    if label.chars().count() > LABEL_CHARS {
        groups.push(Group { title: Some(std::mem::take(&mut label)), side, courses: Vec::new() });
    }
    let rows = course.data.iter().map(|&stars| Course {
        label: std::mem::take(&mut label),
        data: vec![stars],
        ..Course::default()
    });
    groups.last_mut().expect("the group of the course was just added").courses.extend(rows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Row, StarData};

    #[test]
    fn everything_is_kept_in_two_columns_of_single_bytes() {
        let stars = |offset, mask| StarData { offset, mask };
        let group = |title: &str, side, courses| Group { title: Some(title.into()), side, courses };
        let wide = Course { data: vec![stars(2, 1), stars(2, 1), stars(5, 28)], ..Course::new("Warp Points", 0, 0) };
        let layout = Layout {
            groups: vec![
                group("Bottom", Side::Bottom, vec![]),
                group("Right", Side::Right, vec![Course::new("B1", 27, 1)]),
                group("Left", Side::Left, vec![wide, Course::new("01", 12, 3)]),
                group(
                    "Top",
                    Side::Top,
                    vec![Course { data: vec![stars(8, 1), stars(9, 1)], ..Course::new("T", 0, 0) }],
                ),
            ],
            arrangement: Arrangement::ParallelLauncher,
            ..Layout::default()
        };
        let fitted = layout.fitted();
        let rows = |side| {
            let rows = fitted.rows(side).map(|row| match row {
                Row::Title(title) => title.to_owned(),
                Row::Course(course) => format!("{}:{}:{}", course.label, course.data[0].offset, course.data[0].mask),
            });
            rows.collect::<Vec<_>>()
        };
        let left = ["Top", "T:8:1", ":9:1", "Left", "Warp Points", ":2:1", ":2:1", ":5:28", "01:12:3", "Bottom"];
        assert_eq!(rows(Side::Left), left);
        assert_eq!(rows(Side::Right), ["Right", "B1:27:1"]);
        assert_eq!(fitted.star_total(), layout.star_total());
        assert_eq!(fitted.fitted(), fitted);
    }
}
