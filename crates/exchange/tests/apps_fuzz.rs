//! Dữ liệu cụt hay bị xáo trộn của app khác chỉ được cho ra lời báo lỗi, không bao giờ làm app dừng.

use std::{collections::BTreeMap, fs, io, path::Path};

use s1post_exchange::{Beside, Chosen, Source, formats};
use serde_json::Map;

/// Mỗi mục là một thư mục mẫu: các file trong đó đọc được lẫn nhau.
const FOLDERS: [&str; 10] = [
    "har",
    "insomnia",
    "insomnia/data",
    "bruno",
    "bruno/shop",
    "bruno/open",
    "hoppscotch",
    "thunder",
    "thunder/thunder-tests",
    "http",
];

#[derive(Clone, Default)]
struct Files(BTreeMap<String, Vec<u8>>);

impl Files {
    fn load(folder: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(folder);
        let mut files = Self::default();
        files.walk(&root, "");
        assert!(!files.0.is_empty(), "không có file mẫu nào ở {folder}");
        files
    }

    fn walk(&mut self, dir: &Path, prefix: &str) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                self.walk(&entry.path(), &format!("{name}/"));
            } else {
                self.0.insert(name, fs::read(entry.path()).unwrap());
            }
        }
    }
}

impl Beside for Files {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        let found = self.0.get(reference).ok_or(io::ErrorKind::NotFound)?;
        Ok(found.clone())
    }

    fn list(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}

/// Dãy số giả ngẫu nhiên có hạt giống cố định, để lần nào hỏng cũng hỏng lại được.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides.max(1) as u64) as usize
    }
}

fn read(path: &str, bytes: &[u8], beside: &Files) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let source = Source { name, bytes };
    let empty = Map::new();
    for format in formats().iter().filter(|one| one.recognizes(&source)) {
        let chosen = Chosen::new(format.options(), &empty);
        let _ = format.read(&source, &chosen, beside);
    }
}

/// File đứng đầu của thư mục: chính những file mà định dạng của gói này nhận.
fn sources(files: &Files) -> Vec<String> {
    files
        .0
        .iter()
        .filter(|(path, bytes)| {
            let name = path.rsplit('/').next().unwrap_or(path);
            let source = Source { name, bytes };
            !path.contains('/') && formats().iter().any(|one| one.recognizes(&source))
        })
        .map(|(path, _)| path.clone())
        .collect()
}

#[test]
fn a_cut_off_file_never_stops_the_app() {
    for folder in FOLDERS {
        let files = Files::load(folder);
        let sources = sources(&files);
        for (path, bytes) in &files.0 {
            let step = bytes.len() / 60 + 1;
            for end in (0..bytes.len()).step_by(step) {
                let mut cut = files.clone();
                cut.0.insert(path.clone(), bytes[..end].to_vec());
                if sources.contains(path) {
                    read(path, &bytes[..end], &cut);
                } else if let Some(source) = sources.first() {
                    read(source, &cut.0[source], &cut);
                }
            }
        }
    }
}

fn shuffle(bytes: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut lines: Vec<Vec<u8>> = bytes.split(|b| *b == b'\n').map(<[u8]>::to_vec).collect();
    for _ in 0..=dice.roll(4) {
        let at = dice.roll(lines.len());
        let other = dice.roll(lines.len());
        match dice.roll(6) {
            0 => lines.swap(at, other),
            1 if lines.len() > 1 => drop(lines.remove(at)),
            2 => lines[at] = lines[other].clone(),
            3 => {
                let cut = dice.roll(lines[at].len() + 1);
                lines[at] = lines[at].split_off(cut);
            }
            4 => {
                let marks: [&[u8]; 8] = [b"{{", b"}", b"\"", b"<<", b"{%", b"[", b"'", b"`${"];
                let mark = marks[dice.roll(marks.len())];
                let place = dice.roll(lines[at].len() + 1);
                lines[at].splice(place..place, mark.iter().copied());
            }
            _ if !lines[at].is_empty() => {
                let place = dice.roll(lines[at].len());
                lines[at][place] = dice.roll(256) as u8;
            }
            _ => {}
        }
    }
    lines.join(&b'\n')
}

#[test]
fn a_shuffled_file_never_stops_the_app() {
    let mut dice = Dice(0x5150_0057);
    for folder in FOLDERS {
        let files = Files::load(folder);
        let sources = sources(&files);
        let paths: Vec<&String> = files.0.keys().collect();
        for _ in 0..300 {
            let path = paths[dice.roll(paths.len())];
            let mut broken = files.clone();
            broken
                .0
                .insert(path.clone(), shuffle(&files.0[path], &mut dice));
            let source = match sources.contains(path) {
                true => path,
                false => &sources[dice.roll(sources.len())],
            };
            read(source, &broken.0[source], &broken);
        }
    }
}

#[test]
fn hostile_shapes_never_stop_the_app() {
    let deep = "[".repeat(100_000);
    let open = "{{".repeat(50_000);
    let cycle = r#"{"_type":"export","__export_format":4,"resources":[
        {"_id":"w","_type":"workspace","name":"w"},
        {"_id":"a","_type":"request_group","parentId":"w","name":"a"},
        {"_id":"a","_type":"request_group","parentId":"a","name":"a"}]}"#;
    let folders = r#"{"client":"Thunder Client","collectionName":"c","requests":[],
        "folders":[{"_id":"a","name":"a","containerId":""},{"_id":"a","name":"a","containerId":"a"}]}"#;
    let cases = [
        ("a.har", format!("{{\"log\":{{\"entries\":{deep}")),
        (
            "a.json",
            format!("{{\"_type\":\"export\",\"resources\":{deep}"),
        ),
        (
            "a.yaml",
            format!("type: collection.insomnia.rest/5.0\ncollection: {deep}"),
        ),
        (
            "opencollection.yml",
            format!("opencollection: 1\nitems: {deep}"),
        ),
        ("a.bru", format!("meta {{\n{open}\n}}\n")),
        (
            "a.http",
            format!("GET https://a.test/{open}\n\n> {{% {open}"),
        ),
        ("a.json", cycle.to_owned()),
        ("b.json", folders.to_owned()),
    ];
    for (name, text) in cases {
        read(name, text.as_bytes(), &Files::default());
    }
}
