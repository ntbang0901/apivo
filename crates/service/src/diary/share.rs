//! Đoạn cuối của nhật ký, để người dùng dán vào chỗ ai cũng đọc được. Nhật ký chỉ nằm trên máy họ nên
//! còn giữ tên máy chủ và đường dẫn file; bản để dán thì không.

/// Số dòng cuối được đưa ra.
const LINES: usize = 200;

pub(crate) fn tail(log: &str) -> String {
    let lines = log.lines().map(without_places).collect::<Vec<_>>();
    lines[lines.len().saturating_sub(LINES)..].join("\n")
}

fn without_places(line: &str) -> String {
    if line.starts_with("    ") && is_step(line.trim_start()) {
        return line.into();
    }
    let mut kept = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(['/', '\\']) {
        let start = rest[..at].rfind([' ', '(']).map_or(0, |space| space + 1);
        // Đường dẫn có thể chứa dấu cách, nên phần giấu kéo tới chỗ câu chắc chắn sang ý khác.
        let end = [": ", " ("]
            .iter()
            .filter_map(|stop| rest[at..].find(stop))
            .min()
            .map_or(rest.len(), |stop| at + stop);
        let place = &rest[start..end];
        kept += &rest[..start];
        kept += if is_source(place) { place } else { "…" };
        rest = &rest[end..];
    }
    kept + rest
}

/// Một bước trong mã của app.
fn is_step(line: &str) -> bool {
    line.contains("tauri://localhost/")
        || line.contains("http://tauri.localhost/")
        || line.starts_with("s1post")
        || line.starts_with("<s1post")
}

/// Chỗ trong mã nguồn, ví dụ `crates/a/src/b.rs:1:2`.
fn is_source(place: &str) -> bool {
    let is_ours = place.starts_with("crates/") || place.starts_with("app/src-tauri/");
    is_ours && !place.contains(' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_folders_are_left_out() {
        for (line, shared) in [
            (
                "t  app opened 0.2.1, linux x86_64",
                "t  app opened 0.2.1, linux x86_64",
            ),
            (
                "t  item.read failed: không tới được https://api.cua-toi.vn/… (hết giờ)",
                "t  item.read failed: không tới được … (hết giờ)",
            ),
            (
                "t  tree.read failed: không đọc được ~/Kho của tôi/Đơn hàng.yaml: hết chỗ",
                "t  tree.read failed: không đọc được …: hết chỗ",
            ),
            (r"t  hỏng C:\Users\an\kho mới", "t  hỏng …"),
            (
                "t  crashed at crates/a/src/b.rs:1:2 (thread main): lỗi",
                "t  crashed at crates/a/src/b.rs:1:2 (thread main): lỗi",
            ),
            (
                "    draw@tauri://localhost/assets/index.js:12:345",
                "    draw@tauri://localhost/assets/index.js:12:345",
            ),
            ("    g@https://cua-toi.vn/a.js:4:5", "    …"),
        ] {
            assert_eq!(without_places(line), shared);
        }
    }

    #[test]
    fn only_the_latest_lines_are_shared() {
        let log = (0..500).map(|n| format!("dòng {n}\n")).collect::<String>();
        let shared = tail(&log);
        assert_eq!(shared.lines().count(), LINES);
        assert!(shared.starts_with("dòng 300\n") && shared.ends_with("dòng 499"));
    }
}
