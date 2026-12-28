//! The parts of `Intl` not done: say clearly what is missing instead of guessing.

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
        "the locale \"ko-KR\"",
        "the option \"notation\" with the value \"compact\"",
        "the option \"style\" with the value \"unit\"",
        "weekday and month names for this locale",
        "the option \"calendar\" with the value \"chinese\"",
        "Intl.ListFormat",
    ];
    let expected: Vec<String> = missing
        .iter()
        .map(|what| format!("RangeError: not supported by s1post in Intl yet: {what}"))
        .collect();
    assert_eq!(host.printed(), expected.join("\n"));
}

/// These functions are mostly used for printing, so they are not worth breaking the script.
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
    assert!(warned[0].starts_with("not supported when formatting numbers and dates, so the result may differ: the locale \"ko-KR\""));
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
