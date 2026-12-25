use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Layout, Row, Side};
use stardisplay_core::locate::{SCAN_WORDS, locate};
use stardisplay_core::rom::Rom;

fn golden(kind: &str) -> Vec<Vec<&'static str>> {
    let lines = include_str!("golden.tsv").lines().map(|line| line.split('\t').collect::<Vec<_>>());
    lines.filter(|fields| fields[0] == kind).map(|fields| fields[1..].to_vec()).collect()
}

fn hash(data: &[u8]) -> String {
    Sha256::digest(data).iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    })
}

fn icon_hash(icon: &Icon) -> String {
    let pixels = icon.rgba().chunks(4).flat_map(|p| if p[3] == 0 { vec![0; 4] } else { p.to_vec() });
    hash(&pixels.collect::<Vec<_>>())
}

fn rows_hash(layout: &Layout) -> String {
    let side = |side| {
        layout.rows(side).fold(String::new(), |mut out, row| {
            match row {
                Row::Title(title) => writeln!(out, "T|{title}"),
                Row::Course(c) => {
                    let (stars, light) = (c.stars().unwrap(), c.highlight);
                    let extra = c.extra_icon as u8;
                    let (offset, mask) = (stars.offset, stars.mask);
                    writeln!(out, "S|{}|{offset}|{mask}|{}|{}|{extra}", c.label, light.offset, light.mask)
                }
            }
            .unwrap();
            out
        })
    };
    hash(format!("{}--\n{}", side(Side::Left), side(Side::Right)).as_bytes())[..16].to_owned()
}

fn fixtures(dir: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(dir);
    if !path.is_dir() {
        eprintln!("SKIPPED: no fixtures at {}", path.display());
        return None;
    }
    Some(path)
}

#[test]
fn default_layout() {
    let layout = Layout::default();
    assert_eq!(golden("default"), [[layout.star_total().to_string(), rows_hash(&layout)]]);
}

#[test]
fn derived_icons() {
    let gold = Icon::decode(include_bytes!("hard_edged_star.png")).unwrap();
    let hollow_alpha: Vec<u8> = gold.desaturated().hollowed(2).rgba().iter().skip(3).step_by(4).copied().collect();
    let actual = HashMap::from([
        ("source", icon_hash(&gold)),
        ("dark", icon_hash(&gold.desaturated())),
        ("inverted", icon_hash(&gold.inverted())),
        ("outline", icon_hash(&gold.outline())),
        ("empty alpha", hash(&hollow_alpha)),
        ("saturated", icon_hash(&gold.saturated())),
        ("hue 0.00", icon_hash(&gold.with_hue(0.0))),
        ("hue 0.30", icon_hash(&gold.with_hue(0.3))),
        ("hue 0.55", icon_hash(&gold.with_hue(0.55))),
        ("hue 0.95", icon_hash(&gold.with_hue(0.95))),
    ]);
    for expected in golden("icon") {
        assert_eq!(actual[expected[0]], expected[1], "{} icon", expected[0]);
    }
}

#[test]
fn save_data_is_located() {
    let Some(dir) = fixtures("dumps") else { return };
    for expected in golden("dump") {
        let dump = std::fs::read(dir.join(expected[0])).unwrap();
        let words = dump.chunks_exact(4).map(|w| u32::from_be_bytes(w.try_into().unwrap()));
        let ram: Vec<u32> = words.take(SCAN_WORDS).collect();
        let found = locate(&ram).unwrap();
        let (buffer, code) = (found.buffer | 0x8000_0000, found.code_addr);
        let actual = [buffer, found.buffer_size, found.copy_size, code].map(|n| format!("{n:x}"));
        assert_eq!(expected[1..], actual, "{}", expected[0]);
    }
}

#[test]
fn roms_are_understood() {
    let Some(dir) = fixtures("roms") else { return };
    let mut expected: HashMap<(&str, &str), &str> = HashMap::new();
    for line in golden("rom") {
        expected.insert((line[0], line[1]), line[2]);
    }
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let data = std::fs::read(&path).unwrap();
        let id = hash(&data)[..16].to_owned();
        if !expected.contains_key(&(&id, "name")) {
            continue;
        }
        let check = |what: &str, actual: String| {
            let expected = expected[&(id.as_str(), what)];
            assert!(actual == expected, "{what} of {}:\n{actual}\n{expected}", path.display());
        };
        let rom = Rom::new(data);
        check("name", rom.name());
        let hex = |list: &[u32]| list.iter().map(|n| format!("{n:x}")).collect::<Vec<_>>().join(",");
        let b = rom.behaviours();
        check("behaviours", [&b.red_coins, &b.secrets, &b.panels].map(|list| hex(list)).join(";"));

        let show = |n: Option<u32>| n.map_or("x".to_owned(), |n| n.to_string());
        let mut collectables = Vec::new();
        for level in 0..0x28 {
            for area in 0..5 {
                for star in 0..8 {
                    let totals = rom.totals(level, area, star);
                    let text = [totals.red_coins, totals.secrets, totals.panels].map(show).join("/");
                    if text != "0/0/0" {
                        collectables.push(format!("{level}:{area}:{star}={text}"));
                    }
                }
            }
        }
        check("collectables", collectables.join(" "));

        let mut layout = Layout::default();
        let masks = rom
            .import_star_masks(&mut layout)
            .map(|()| layout.star_data().map(|stars| stars.mask.to_string()).collect::<Vec<_>>().join(","));
        check("masks", masks.unwrap_or("x".into()));
        check("icon", rom.star_icon().map_or("x".into(), |icon| icon_hash(&icon)));
        checked += 1;
    }
    assert!(checked > 0, "none of the ROMs have recorded results");
    eprintln!("checked {checked} ROMs");
}

#[test]
fn published_layouts_load() {
    let Some(dir) = fixtures("layouts") else { return };
    let mut failures = Vec::new();
    for expected in golden("layout") {
        let name = expected[0];
        let layout = match Layout::parse(&std::fs::read_to_string(dir.join(name)).unwrap()) {
            Ok(layout) => layout,
            Err(e) => {
                failures.push(format!("{name}: {e}"));
                continue;
            }
        };
        // C# gives up on a layout with a damaged icon. Loading it anyway is on purpose.
        if expected[1] == "error" {
            continue;
        }
        let icon = &layout.icons.collected;
        let actual = [
            layout.stars_shown.to_string(),
            layout.star_total().to_string(),
            (layout.icons.hollow as u8).to_string(),
            format!("{}x{}", icon.width(), icon.height()),
            rows_hash(&layout),
        ];
        if expected[1..] != actual {
            failures.push(format!("{name}: expected {:?}, got {actual:?}", &expected[1..]));
        }
        let written = Layout::parse(&layout.to_jsml()).unwrap();
        if rows_hash(&written) != rows_hash(&layout) || written.icons != layout.icons {
            failures.push(format!("{name}: changed by writing and reading it back"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
