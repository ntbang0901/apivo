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
