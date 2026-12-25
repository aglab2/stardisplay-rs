use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use stardisplay_core::edit::{SaveEdit, Warp};
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Layout, Row, Side, StarData};
use stardisplay_core::locate::{SCAN_WORDS, SaveLocation, locate};
use stardisplay_core::memory::{N64Memory, ReadError, WriteError};
use stardisplay_core::rom::Rom;
use stardisplay_core::save::SaveFile;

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

struct Ram(RefCell<Vec<u32>>);

impl N64Memory for Ram {
    fn read_ram(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
        let at = addr as usize / 4;
        out.copy_from_slice(&self.0.borrow()[at..at + out.len()]);
        Ok(())
    }

    fn read_rom(&self, addr: u32, _: &mut [u32]) -> Result<(), ReadError> {
        Err(ReadError { addr })
    }

    fn write_ram(&self, addr: u32, words: &[u32]) -> Result<(), WriteError> {
        let at = addr as usize / 4;
        self.0.borrow_mut()[at..at + words.len()].copy_from_slice(words);
        Ok(())
    }
}

const SAVES: u32 = 0x20_7700;

fn vanilla() -> SaveLocation {
    SaveLocation { buffer: SAVES, buffer_size: 0x200, copy_size: 0x38, code_addr: 0, code: Vec::new() }
}

fn test_save(seed: u32) -> SaveFile {
    SaveFile::new((0..0x70).map(|i| (i * 37 + seed) as u8).collect())
}

fn edited(edits: &[SaveEdit], layout: &Layout) -> String {
    let ram = Ram(RefCell::new(vec![0x1111_1111; 0x10_0000]));
    let words: Vec<u32> = test_save(0).bytes().as_chunks().0.iter().map(|word| u32::from_be_bytes(*word)).collect();
    ram.write_ram(SAVES, &words).unwrap();
    for &edit in edits {
        vanilla().edit(&ram, 0, edit, layout).unwrap();
    }
    let mut file = vec![0; 0x70 / 4];
    ram.read_ram(SAVES, &mut file).unwrap();
    let file: Vec<u8> = file.iter().flat_map(|word| word.to_be_bytes()).collect();
    format!("{}:{}", &hash(&file)[..16], ram.0.borrow()[0x33_b218 / 4] as u16)
}

fn save_edits(layout: &Layout) -> [String; 3] {
    let shown = |stars: StarData| StarData { mask: stars.mask & layout.shown_mask(), ..stars };
    let labels: Vec<SaveEdit> = layout.star_data().map(|stars| SaveEdit::ToggleStars(shown(stars))).collect();
    let eeprom = hash(&test_save(layout.star_total()).to_eeprom())[..16].to_owned();
    [edited(&[SaveEdit::Complete], layout), edited(&labels, layout), eeprom]
}

#[test]
fn edits_to_the_default_layout() {
    let expected = golden("save").into_iter().find(|fields| fields[0] == "default").unwrap();
    assert_eq!(expected[1..], save_edits(&Layout::default()));
}

#[test]
fn warps() {
    let ram = Ram(RefCell::new(vec![0x1111_1111; 0x10_0000]));
    vanilla().warp(&ram, Warp { level: 0x18, area: 2, node: 10 }).unwrap();
    let ram = ram.0.borrow();
    let changed = ram.iter().enumerate().filter(|(_, word)| **word != 0x1111_1111);
    let changed: Vec<String> = changed.map(|(at, word)| format!("{:x}={word:08x}", at * 4)).collect();
    assert_eq!(golden("warp"), [[changed.join(",")]]);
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
    let saves = golden("save");
    let saves: HashMap<_, _> = saves.iter().map(|fields| (fields[0], &fields[1..])).collect();
    let mut failures = Vec::new();
    for expected in golden("layout") {
        let name = expected[0];
        let layout = match Layout::parse(&std::fs::read_to_string(dir.join(name)).unwrap()) {
            Ok(layout) => layout.fitted(),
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
        let edits = save_edits(&layout);
        // C# writes nothing when a row lies outside of the file
        let same = saves[name].iter().zip(&edits).all(|(expected, actual)| *expected == "x" || expected == actual);
        if !same {
            failures.push(format!("{name}: expected {:?}, got {edits:?}", saves[name]));
        }
        let written = Layout::parse(&layout.to_text()).unwrap();
        if rows_hash(&written) != rows_hash(&layout) || written.icons != layout.icons {
            failures.push(format!("{name}: changed by writing and reading it back"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

fn drawn_hash(layout: &Layout) -> String {
    let mut out = String::new();
    for (side, name) in [(Side::Top, "top"), (Side::Left, "left"), (Side::Right, "right"), (Side::Bottom, "bottom")] {
        for row in layout.rows(side) {
            match row {
                Row::Title(title) => writeln!(out, "{name}|{title}"),
                Row::Course(course) => {
                    let stars = (0..).map(|column| layout.clicked(course, Some(column))).take_while(|s| !s.is_empty());
                    let stars: Vec<_> =
                        stars.map(|s| format!("{}.{}", s[0].offset, s[0].mask.trailing_zeros())).collect();
                    writeln!(out, "{name}|{}|{}", course.label, stars.join(","))
                }
            }
            .unwrap();
        }
    }
    hash(out.as_bytes())[..16].to_owned()
}

#[test]
fn parallel_launcher_layouts_keep_every_star() {
    let Some(dir) = fixtures("layouts") else { return };
    for expected in golden("parallel") {
        let name = expected[0];
        let Ok(text) = std::fs::read_to_string(dir.join(name)) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let layout = Layout::parse(&text).unwrap();
        let written = Layout::parse(&layout.to_text()).unwrap();
        assert_eq!(written, layout, "{name}: changed by writing and reading it back");
        let actual = [layout.star_total().to_string(), drawn_hash(&layout), rows_hash(&layout.fitted())];
        assert_eq!(expected[1..], actual, "{name}");
        assert_eq!(layout.fitted().star_total(), layout.star_total(), "{name}");
    }
}
