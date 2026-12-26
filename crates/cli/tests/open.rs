//! Những lần `s1post open` không gọi app, vì thứ được đưa vào không mở được.

mod support;

use support::Place;

#[test]
fn a_folder_that_is_not_there_is_reported() {
    let place = Place::new();
    let ran = place.s1post(&["open", "khong-co"]).exits(2);
    assert!(
        ran.err.contains("không thấy thư mục khong-co"),
        "{}",
        ran.err
    );
}

#[test]
fn a_file_is_not_a_workspace() {
    let place = Place::new();
    place.file("c.json", "{}");
    let ran = place.s1post(&["./c.json"]).exits(2);
    assert!(ran.err.contains("./c.json là file"), "{}", ran.err);
    assert!(ran.err.contains("thư mục"), "{}", ran.err);
}

#[test]
fn only_links_of_the_app_can_be_opened() {
    let place = Place::new();
    for link in ["https://a.test/", "s1post://open?item=b", "s1post://xoa"] {
        let ran = place.s1post(&["open", link]).exits(2);
        assert!(ran.err.contains("link"), "{link}: {}", ran.err);
    }
}

#[test]
fn a_folder_typed_like_a_command_gets_a_hint() {
    let place = Place::new();
    std::fs::create_dir(place.path("runn")).unwrap();
    let ran = place.s1post(&["runn"]).exits(2);
    assert!(ran.err.contains("s1post open runn"), "{}", ran.err);
}

#[test]
fn nothing_opens_when_one_of_them_is_wrong() {
    let place = Place::new();
    std::fs::create_dir(place.path("kho")).unwrap();
    let ran = place.s1post(&["open", "kho", "lac"]).exits(2);
    assert!(ran.err.contains("lac"), "{}", ran.err);
}
