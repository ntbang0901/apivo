//! Tên gõ ở dòng lệnh trỏ tới đúng monitor, kể cả khi trong thùng còn cái trùng tên.

mod support;

use support::monitors::{command, workspace};

#[test]
fn a_deleted_monitor_does_not_shadow_the_new_one_with_the_same_name() {
    let place = workspace();
    let create = ["create", "--collection", "Đơn hàng", "--no-run-now"];
    command(&place, &create).exits(0);
    command(&place, &["delete", "Đơn hàng", "--yes"]).exits(0);
    command(&place, &create).exits(0);
    let now = command(&place, &["list", "--json"]).exits(0).json();
    let kept = now[0]["id"].as_str().unwrap();

    let shown = command(&place, &["get", "Đơn hàng", "--json"])
        .exits(0)
        .json();
    assert_eq!(shown["monitor"]["id"], kept);
    command(&place, &["runs", "Đơn hàng"]).exits(0);
    command(&place, &["metrics", "Đơn hàng"]).exits(0);
    command(&place, &["delete", "Đơn hàng", "--yes"]).exits(0);
    let left = command(&place, &["list", "--json"]).exits(0).json();
    assert_eq!(left.as_array().unwrap().len(), 0);

    // Hai cái cùng tên nằm trong thùng thì không đoán hộ cái nào.
    let both = command(&place, &["get", "Đơn hàng"]).exits(2);
    assert!(both.err.contains("Gọi bằng ID"), "{}", both.err);
}

#[test]
fn get_shows_how_the_monitor_sends_not_only_what_it_runs() {
    let place = workspace();
    std::fs::write(place.path("kho/don.csv"), "ma\nk1\n").unwrap();
    let create = [
        "create",
        "--collection",
        "c1",
        "--no-run-now",
        "-d",
        "don.csv",
        "-n",
        "3",
        "--retry",
        "2",
        "--timeout",
        "30s",
        "--delay",
        "100ms",
        "--insecure",
        "--block-redirects",
    ];
    command(&place, &create).exits(0);

    let shown = command(&place, &["get", "Đơn hàng"]).exits(0);

    let said = |key: &str| {
        let line = shown.out.lines().find(|line| line.starts_with(key));
        line.map(|line| line[key.len()..].trim().to_owned())
    };
    assert_eq!(
        said("File dữ liệu:").as_deref(),
        Some("don.csv"),
        "{}",
        shown.out
    );
    assert_eq!(said("Số vòng:").as_deref(), Some("3"));
    assert_eq!(said("Gửi lại:").as_deref(), Some("2 lần"));
    assert_eq!(said("Giới hạn:").as_deref(), Some("30 s"));
    assert_eq!(said("Nghỉ:").as_deref(), Some("100 ms"));
    assert_eq!(said("Chứng chỉ:").as_deref(), Some("không kiểm tra"));
    assert_eq!(said("Chuyển hướng:").as_deref(), Some("không theo"));
}

#[test]
fn get_names_the_dataset_and_the_mock_a_monitor_runs_with() {
    let place = workspace();
    command(&place, &["create", "--collection", "c1", "--no-run-now"]).exits(0);
    std::fs::create_dir_all(place.path("kho/datasets")).unwrap();
    let dataset = "id: d1\nname: Khách\nviews:\n  - id: v1\n    name: giỏi\n    query: SELECT 1\n";
    std::fs::write(place.path("kho/datasets/khach.yaml"), dataset).unwrap();
    let dir = place.path("kho/monitors");
    let file = std::fs::read_dir(&dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let doc = std::fs::read_to_string(&file).unwrap();
    let more = "  rows:\n    dataset: d1\n    view: v1\n  mocks:\n    - url: https://api.test\n      mock: m9\n";
    let doc = match doc.contains("\nrun:\n") {
        true => doc.replace("\nrun:\n", &format!("\nrun:\n{more}")),
        false => format!("{doc}run:\n{more}"),
    };
    std::fs::write(&file, doc).unwrap();

    let shown = command(&place, &["get", "Đơn hàng"]).exits(0);
    for said in [
        "Khách, view giỏi",
        "(không còn nữa) trả lời thay https://api.test",
        "mock trả lời thay cho server thật không còn nữa",
    ] {
        assert!(shown.out.contains(said), "{}", shown.out);
    }

    std::fs::write(place.path("kho/don.csv"), "ma\nk1\n").unwrap();
    command(&place, &["update", "Đơn hàng", "-d", "don.csv"]).exits(0);
    let shown = command(&place, &["get", "Đơn hàng"]).exits(0);
    assert!(shown.out.contains("don.csv"), "{}", shown.out);
    assert!(!shown.out.contains("view giỏi"), "{}", shown.out);
}

#[test]
fn a_time_limit_the_monitor_would_not_keep_is_refused() {
    let place = workspace();
    command(&place, &["create", "--collection", "c1", "--no-run-now"]).exits(0);
    for args in [
        &["update", "Đơn hàng", "--timeout", "2h"][..],
        &["update", "Đơn hàng", "--timeout", "500ms"],
        &["run", "Đơn hàng", "--timeout", "1ms"],
    ] {
        let refused = command(&place, args).exits(2);
        assert!(refused.err.contains("1s tới 1h"), "{}", refused.err);
    }
    command(&place, &["update", "Đơn hàng", "--timeout", "1h"]).exits(0);
    command(&place, &["update", "Đơn hàng", "--timeout", "0"]).exits(0);
}

/// File đang dở, chẳng hạn còn dấu xung đột của Git: không được bịa cấu hình mặc định cho nó, cũng
/// không được ghi đè.
#[test]
fn a_broken_monitor_file_is_reported_where_it_is_wrong_and_left_alone() {
    let place = workspace();
    let broken =
        "id: m1\nname: Đang sửa\ntargets: [r1]\nschedule:\n  cron: '0 8 * * *'\n<<<<<<< HEAD\n";
    std::fs::create_dir_all(place.path("kho/monitors")).unwrap();
    std::fs::write(place.path("kho/monitors/dang-sua.yaml"), broken).unwrap();

    let shown = command(&place, &["get", "m1"]).exits(0);
    assert!(shown.out.contains("dòng "), "{}", shown.out);
    assert!(shown.out.contains(", cột "), "{}", shown.out);
    for made_up in ["Chạy:", "Environment:", "Lịch:"] {
        assert!(!shown.out.contains(made_up), "{}", shown.out);
    }

    let resumed = command(&place, &["resume", "m1"]).exits(0);
    assert!(!resumed.out.contains("lịch để trống"), "{}", resumed.out);
    assert!(resumed.out.contains("không đọc được"), "{}", resumed.out);

    for change in [&["--retry", "1"][..], &["--collection", "c1"]] {
        let mut args = vec!["update", "m1"];
        args.extend(change);
        let refused = command(&place, &args).exits(2);
        assert!(refused.err.contains("không đọc được"), "{}", refused.err);
    }
    let kept = std::fs::read_to_string(place.path("kho/monitors/dang-sua.yaml")).unwrap();
    assert_eq!(kept, broken);
}
