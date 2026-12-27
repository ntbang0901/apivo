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
