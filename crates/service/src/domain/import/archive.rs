use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};

use zip::ZipArchive;

/// File nén độc hại có thể bung ra hàng trăm GB, nên đếm số byte thật sự đọc được chứ không tin con số
/// ghi trong file.
const MOST_BYTES: u64 = 1024 * 1024 * 1024;
const MOST_FILES: usize = 20_000;

pub(super) fn is_zip(name: &str, bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") && !name.to_ascii_lowercase().ends_with(".xlsx")
}

/// Bung file nén trong bộ nhớ. Câu lỗi là cho người dùng.
pub(super) fn unpack(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    unpack_up_to(bytes, MOST_BYTES)
}

fn unpack_up_to(bytes: &[u8], limit: u64) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let broken = |_| "file nén bị hỏng hoặc tải chưa xong. Hãy tải lại rồi thử lần nữa".to_owned();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    if archive.len() > MOST_FILES {
        return Err(format!(
            "file nén có hơn {MOST_FILES} file; hãy giải nén rồi chọn đúng thư mục cần nhập"
        ));
    }
    let mut files = BTreeMap::new();
    let mut left = limit;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(broken)?;
        // Tên đi ngược ra ngoài hoặc tuyệt đối không có trong file nén do app nào xuất ra.
        let Some(path) = file.enclosed_name().filter(|_| file.is_file()) else {
            continue;
        };
        let path = path.to_string_lossy().replace('\\', "/");
        let mut content = vec![];
        let read = file.take(left + 1).read_to_end(&mut content);
        read.map_err(|_| format!("không giải nén được {path}"))?;
        left = left.checked_sub(content.len() as u64).ok_or_else(|| {
            format!(
                "file nén bung ra lớn hơn {} MB; hãy giải nén rồi chọn đúng thư mục cần nhập",
                limit / 1024 / 1024
            )
        })?;
        files.insert(path, content);
    }
    Ok(files)
}

#[cfg(test)]
pub(super) mod tests {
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
        assert!(unpack_up_to(&bytes, 4096).unwrap_err().contains("bung ra"));
        assert!(unpack_up_to(&bytes, 6000).is_ok());
    }

    #[test]
    fn a_cut_file_is_an_error_and_not_a_crash() {
        let bytes = pack(&[("a.json", b"{}")]);
        assert!(unpack(&bytes[..bytes.len() - 5]).is_err());
    }
}
