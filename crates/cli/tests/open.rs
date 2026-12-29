//! The `apivo open` calls that do not start the app, because what was given cannot be opened.

mod support;

use support::Place;

#[test]
fn a_folder_that_is_not_there_is_reported() {
    let place = Place::new();
    let ran = place.apivo(&["open", "missing"]).exits(2);
    assert!(ran.err.contains("folder missing not found"), "{}", ran.err);
}

#[test]
fn a_file_is_not_a_workspace() {
    let place = Place::new();
    place.file("c.json", "{}");
    let ran = place.apivo(&["./c.json"]).exits(2);
    assert!(ran.err.contains("./c.json is a file"), "{}", ran.err);
    assert!(ran.err.contains("folders"), "{}", ran.err);
}

#[test]
fn only_links_of_the_app_can_be_opened() {
    let place = Place::new();
    for link in ["https://a.test/", "apivo://open?item=b", "apivo://delete"] {
        let ran = place.apivo(&["open", link]).exits(2);
        assert!(ran.err.contains("link"), "{link}: {}", ran.err);
    }
}

#[test]
fn a_folder_typed_like_a_command_gets_a_hint() {
    let place = Place::new();
    std::fs::create_dir(place.path("runn")).unwrap();
    let ran = place.apivo(&["runn"]).exits(2);
    assert!(ran.err.contains("apivo open runn"), "{}", ran.err);
}

#[test]
fn nothing_opens_when_one_of_them_is_wrong() {
    let place = Place::new();
    std::fs::create_dir(place.path("kho")).unwrap();
    let ran = place.apivo(&["open", "kho", "lac"]).exits(2);
    assert!(ran.err.contains("lac"), "{}", ran.err);
}
