//! Câu hỏi dạng `{{?Mã OTP}}` được trả lời bằng `--answer`, và thiếu thì không gửi gì.

mod support;

use serde_json::json;
use support::Place;

fn asking(place: &Place) {
    place.collection(json!([
        {"name": "A", "request": {"method": "GET", "url": "{{base}}/a", "header": [
            {"key": "X-Ma", "value": "{{?Mã OTP}}"},
            {"key": "X-Pin", "value": "{{?*PIN}}"},
            {"key": "X-Kho", "value": "{{?Kho=HN|HN|SG}}"},
        ]}},
    ]));
}

#[test]
fn a_question_nobody_can_answer_stops_the_run_before_anything_is_sent() {
    let place = Place::new();
    asking(&place);
    let ran = place.s1post(&["run", "c.json"]).exits(2);
    assert!(ran.err.contains("chưa trả lời: Mã OTP, PIN"), "{}", ran.err);
    assert!(
        ran.err.contains("--answer 'TÊN=CÂU TRẢ LỜI'"),
        "{}",
        ran.err
    );
    assert!(place.server.requests().is_empty());
}

#[test]
fn answers_given_on_the_command_line_reach_the_server_and_masked_ones_stay_hidden() {
    let place = Place::new();
    asking(&place);
    let answers = ["--answer", "Mã OTP=123456", "--answer", "PIN=rat-kin-99"];
    let args = [
        &["run", "c.json", "--verbose", "-r", "cli,json"][..],
        &answers,
    ]
    .concat();
    let ran = place.s1post(&args).exits(0);
    let sent = &place.server.requests()[0];
    assert_eq!(sent.header("X-Ma"), Some("123456"));
    assert_eq!(sent.header("X-Pin"), Some("rat-kin-99"));
    assert_eq!(sent.header("X-Kho"), Some("HN"));
    assert!(!ran.out.contains("rat-kin-99"), "{}", ran.out);
    assert!(!ran.err.contains("rat-kin-99"), "{}", ran.err);
}

#[test]
fn an_answer_outside_the_choices_or_to_no_question_is_said() {
    let place = Place::new();
    asking(&place);
    let answers = ["--answer", "Mã OTP=1", "--answer", "PIN=2222"];
    let wrong = [&["run", "c.json", "--answer", "Kho=DN"][..], &answers].concat();
    let ran = place.s1post(&wrong).exits(2);
    assert!(ran.err.contains("\"Kho\" chỉ nhận HN, SG"), "{}", ran.err);
    assert!(place.server.requests().is_empty());
    let typo = [&["run", "c.json", "--answer", "Kh0=SG"][..], &answers].concat();
    let ran = place.s1post(&typo).exits(0);
    assert!(
        ran.out
            .contains("--answer Kh0: không request nào hỏi câu này"),
        "{}",
        ran.out
    );
}

#[test]
fn a_single_request_is_answered_the_same_way() {
    let place = Place::new();
    let url = place.server.url("/a");
    let header = ["-H", "X-Ma: {{?Mã OTP}}"];
    let missing = [&["send", url.as_str()][..], &header].concat();
    let ran = place.s1post(&missing).exits(2);
    assert!(ran.err.contains("chưa trả lời: Mã OTP"), "{}", ran.err);
    assert!(place.server.requests().is_empty());
    let given = [&missing[..], &["--answer", "Mã OTP=654321"]].concat();
    place.s1post(&given).exits(0);
    assert_eq!(place.server.requests()[0].header("X-Ma"), Some("654321"));
    let preview = [&missing[..], &["--dry-run"]].concat();
    place.s1post(&preview).exits(0);
}

#[test]
fn a_question_cannot_drive_the_terminal() {
    let place = Place::new();
    place.collection(json!([
        {"name": "A", "request": {"method": "GET", "url": "{{base}}/a", "header": [
            {"key": "X", "value": "{{?Mã\u{1b}[2J\u{7} x}}"},
        ]}},
    ]));
    let ran = place.s1post(&["run", "c.json"]).exits(2);
    assert!(ran.err.contains("chưa trả lời: Mã"), "{}", ran.err);
    assert!(!ran.err.contains(['\u{1b}', '\u{7}']), "{:?}", ran.err);
}
