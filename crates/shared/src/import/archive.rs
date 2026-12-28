use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};

use zip::ZipArchive;

use super::files::Files;

/// A hostile archive can unpack to hundreds of GB, so count the bytes actually read instead of
/// trusting the declared size.
const MOST_BYTES: u64 = 1024 * 1024 * 1024;
const MOST_FILES: usize = 20_000;

pub fn is_zip(name: &str, bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") && !name.to_ascii_lowercase().ends_with(".xlsx")
}

/// Unpacks an archive in memory. The message is for the user.
pub fn unpack(bytes: &[u8]) -> Result<Files, String> {
    unpack_up_to(bytes, MOST_BYTES)
}

fn unpack_up_to(bytes: &[u8], limit: u64) -> Result<Files, String> {
    let broken = |_| {
        "the archive is damaged or only partly downloaded. Download it again, then \
        retry"
            .to_owned()
    };
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    if archive.len() > MOST_FILES {
        return Err(format!(
            "the archive holds more than {MOST_FILES} files. Unzip it, then pick just the folder \
                to import"
        ));
    }
    let mut files = BTreeMap::new();
    let mut left = limit;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(broken)?;
        // No app exports an archive with names that climb out of it or are absolute.
        let Some(path) = file.enclosed_name().filter(|_| file.is_file()) else {
            continue;
        };
        let path = path.to_string_lossy().replace('\\', "/");
        let mut content = vec![];
        let read = file.take(left + 1).read_to_end(&mut content);
        read.map_err(|_| format!("could not unzip {path}"))?;
        left = left.checked_sub(content.len() as u64).ok_or_else(|| {
            format!(
                "the archive unpacks to more than {} MB. Unzip it, then pick just the folder to \
                    import",
                limit / 1024 / 1024
            )
        })?;
        files.insert(path, content);
    }
    Ok(files)
}

#[cfg(test)]
pub mod tests {
    use std::io::Write;

    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    pub fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(vec![]));
        for (name, content) in files {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn files_come_out_with_their_paths() {
        let bytes = pack(&[("a/đơn 😀.json", b"{}"), ("b.json", b"")]);
        let files = unpack(&bytes).unwrap();
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            ["a/đơn 😀.json", "b.json"]
        );
        assert!(is_zip("x", &bytes));
    }

    #[test]
    fn paths_that_climb_out_are_dropped() {
        let bytes = pack(&[("../../x.json", b"1"), ("/etc/x", b"2"), ("ok.json", b"3")]);
        let files = unpack(&bytes).unwrap();
        assert!(
            files
                .keys()
                .all(|path| !path.contains("..") && !path.starts_with('/'))
        );
        assert!(files.contains_key("ok.json"));
    }

    #[test]
    fn a_bomb_is_stopped_while_unpacking() {
        let bytes = pack(&[("a", &vec![0; 3000]), ("b", &vec![0; 3000])]);
        assert!(bytes.len() < 1000);
        assert!(
            unpack_up_to(&bytes, 4096)
                .unwrap_err()
                .contains("unpacks to more than")
        );
        assert!(unpack_up_to(&bytes, 6000).is_ok());
    }

    #[test]
    fn a_cut_file_is_an_error_and_not_a_crash() {
        let bytes = pack(&[("a.json", b"{}")]);
        assert!(unpack(&bytes[..bytes.len() - 5]).is_err());
    }
}
