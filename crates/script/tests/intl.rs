//! Phần của `Intl` chưa làm: báo rõ là thiếu gì, không đoán.

mod support;

use s1post_script::LogLevel;
use support::{error_of, run};

#[tokio::test]
async fn what_intl_cannot_do_is_named_in_the_error() {
    let source = "for (const make of [
            () => new Intl.NumberFormat('ko-KR'),
            () => new Intl.NumberFormat('vi', { notation: 'compact' }),
            () => new Intl.NumberFormat('vi', { style: 'unit', unit: 'kilometer' }),
            () => new Intl.DateTimeFormat('de', { month: 'long' }).format(0),
            () => new Intl.DateTimeFormat('vi', { calendar: 'chinese' }),
            () => new Intl.ListFormat('vi'),
        ]) { try { make(); console.log('không báo lỗi'); } catch (error) { console.log(String(error)); } }";
    let (_, host) = run(source).await;
    let missing = [
        "Ngôn ngữ \"ko-KR\"",
        "Tùy chọn \"notation\" với giá trị \"compact\"",
        "Tùy chọn \"style\" với giá trị \"unit\"",
        "Tên thứ và tên tháng của ngôn ngữ này",
        "Tùy chọn \"calendar\" với giá trị \"chinese\"",
        "Intl.ListFormat",
    ];
    let expected: Vec<String> = missing
        .iter()
        .map(|what| format!("RangeError: {what} chưa được s1post hỗ trợ trong Intl"))
        .collect();
    assert_eq!(host.printed(), expected.join("\n"));
}

/// Các hàm này hay chỉ dùng để in ra, nên không đáng làm hỏng script.
#[tokio::test]
async fn to_locale_functions_warn_once_and_fall_back_to_american_style() {
    let source = "for (const n of [1234.5, 2]) console.log(n.toLocaleString('ko-KR'));
        console.log(new Date(0).toLocaleDateString('de', { month: 'long', day: 'numeric', timeZone: 'UTC' }));
        console.log(['b', 'a'].sort((a, b) => a.localeCompare(b, 'ko')));";
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    let console = host.console.lock().unwrap();
    let warned: Vec<&str> = console
        .iter()
        .filter(|(level, _)| *level == LogLevel::Warn)
        .filter_map(|(_, values)| values[0].as_str())
        .collect();
    assert_eq!(warned.len(), 3, "{warned:?}");
    assert!(warned[0].starts_with("Ngôn ngữ \"ko-KR\" chưa được hỗ trợ"));
    let logged: Vec<String> = console
        .iter()
        .filter(|(level, _)| *level == LogLevel::Log)
        .map(|(_, values)| values[0].to_string())
        .collect();
    assert_eq!(
        logged,
        ["\"1,234.5\"", "\"2\"", "\"January 1\"", "[\"a\",\"b\"]"]
    );
}
