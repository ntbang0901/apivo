//! Every sentence the engine says is English. The app translates on its own side, so Vietnamese left
//! here reaches people who chose English.

use std::{
    fs,
    path::{Path, PathBuf},
};

const BILINGUAL: &str = "has both languages and picks by the app language";
const OLD_FILES: &str = "recognizes text earlier versions wrote into people's files";
const COLUMN_NAMES: &str = "saved views refer to these column names";
const LETTERS: &str = "handles the letters themselves";
const LOOKED_FOR: &str = "looks for Vietnamese words in people's data";
const TEST_DATA: &str = "only runs in tests";

/// Files, or folders ending in `/`, that hold Vietnamese on purpose.
const ON_PURPOSE: [(&str, &str); 23] = [
    ("app/src-tauri/src/recover.rs", BILINGUAL),
    ("crates/service/src/domain/intro.rs", BILINGUAL),
    ("crates/service/src/domain/login/page.rs", BILINGUAL),
    ("crates/service/src/templates/", BILINGUAL),
    ("crates/cli/src/manage/init/note.rs", OLD_FILES),
    ("crates/cli/src/manage/score.rs", OLD_FILES),
    (
        "crates/service/src/domain/monitor/background/cron.rs",
        OLD_FILES,
    ),
    ("crates/store/src/convert/check/before.rs", OLD_FILES),
    (
        "crates/store/src/convert/check/runtime_before.js",
        OLD_FILES,
    ),
    ("crates/store/src/convert/example.rs", OLD_FILES),
    ("crates/dataset/src/read/mod.rs", COLUMN_NAMES),
    ("crates/inspect/src/charset.rs", LETTERS),
    ("crates/inspect/src/find/fold.rs", LETTERS),
    ("crates/local/src/history/search.rs", LETTERS),
    ("crates/script/js/src/intl/collate.js", LETTERS),
    ("crates/script/js/src/intl/locales.js", LETTERS),
    ("crates/store/src/workspace/naming.rs", LETTERS),
    ("crates/runner/src/redact/names.rs", LOOKED_FOR),
    ("crates/scan/src/fields.rs", LOOKED_FOR),
    ("crates/store/src/lint.rs", LOOKED_FOR),
    ("crates/cli/src/sample.rs", TEST_DATA),
    ("crates/exchange/src/write/testing.rs", TEST_DATA),
    ("crates/testkit/src/", TEST_DATA),
];

/// Common words with no letter that only Vietnamese uses, so a short phrase such as `file hay folder`
/// or `không có` still shows.
const PLAIN_WORDS: [&str; 10] = [
    " hay ", " khi ", " sau ", " theo ", " trong ", "không", " là ", " và ", " này", " nào",
];

/// Letters only Vietnamese uses. The ones other languages share, such as `é`, are left out.
fn is_vietnamese(letter: char) -> bool {
    matches!(
        letter,
        'ă' | 'Ă' | 'đ' | 'Đ' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | '\u{1ea0}'..='\u{1ef9}'
    )
}

#[test]
fn the_engine_speaks_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut folders = vec![root.join("app/src-tauri/src")];
    for one in children(&root.join("crates")) {
        folders.extend([one.join("src"), one.join("js/src")]);
    }
    let mut wrong = vec![];
    let mut used = [false; ON_PURPOSE.len()];
    let mut read = 0;
    while let Some(folder) = folders.pop() {
        for path in children(&folder) {
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let shown = path.strip_prefix(&root).unwrap().to_str().unwrap();
            let shown = shown.replace('\\', "/");
            if shown.contains("/tests/") || shown.ends_with("tests.rs") {
                continue;
            }
            // Fonts, icons and other binary files hold no sentences.
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            read += 1;
            let Some((line, text)) = first_vietnamese(&text) else {
                continue;
            };
            let place = ON_PURPOSE
                .iter()
                .position(|(place, _)| match place.ends_with('/') {
                    true => shown.starts_with(place),
                    false => shown == *place,
                });
            match place {
                Some(at) => used[at] = true,
                None => wrong.push(format!("{shown}:{line}: {text}")),
            }
        }
    }
    assert!(read > 500, "only {read} files were read");
    assert!(
        wrong.is_empty(),
        "write these in English:\n{}",
        wrong.join("\n")
    );
    let unused: Vec<_> = ON_PURPOSE.iter().zip(used).filter(|one| !one.1).collect();
    assert!(unused.is_empty(), "take these off the list: {unused:?}");
}

/// Nothing for a folder that does not exist, as few crates have a `js/src`.
fn children(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let found = fs::read_dir(folder).into_iter().flatten();
    found.map(|one| one.unwrap().path())
}

/// Stops at the test module of the file, where Vietnamese is ordinary test data.
fn first_vietnamese(text: &str) -> Option<(usize, &str)> {
    let mut lines = text.lines().zip(1..).peekable();
    while let Some((line, at)) = lines.next() {
        let opens_module = lines
            .peek()
            .is_some_and(|(next, _)| next.contains("mod ") && next.ends_with('{'));
        if line == "#[cfg(test)]" && opens_module {
            return None;
        }
        if line.contains(is_vietnamese) || PLAIN_WORDS.iter().any(|word| line.contains(word)) {
            return Some((at, line.trim()));
        }
    }
    None
}
