//! Compares URL with the browsers' shared test suite (web-platform-tests).
//!
//! The `url` crate still differs from the latest standard in places. They are listed in
//! `fixtures/url_deviations.txt`: the test fails when a new deviation appears, and also when an old
//! one disappears without being removed from the list.

mod support;

use rquickjs::CatchResultExt;

const INPUTS: &str = include_str!("fixtures/url_inputs.json");
const KNOWN: &str = include_str!("fixtures/url_deviations.txt");

#[test]
fn urls_match_node_except_for_listed_deviations() {
    let context = support::context();
    let actual: Vec<String> = context.with(|ctx| {
        s1post_webapi::install(&ctx).catch(&ctx).unwrap();
        support::eval(&ctx, include_str!("support/prelude.js"));
        support::eval(&ctx, &format!("const DATA = {INPUTS};"));
        ctx.eval(
            "(() => {
              const bad = [];
              const compare = (label, expected, run) => {
                let actual = null;
                try { actual = parts(run()); } catch {}
                if (JSON.stringify(actual) !== JSON.stringify(expected)) bad.push(label.toWellFormed());
              };
              for (const { input, base, expected } of DATA.cases) {
                compare('parse ' + JSON.stringify([input, base]), expected, () => (base === null ? new URL(input) : new URL(input, base)));
              }
              for (const { href, key, value, expected } of DATA.setters) {
                compare('set ' + JSON.stringify([href, key, value]), expected, () => { const u = new URL(href); u[key] = value; return u; });
              }
              return bad;
            })()",
        )
        .catch(&ctx)
        .unwrap()
    });
    let known: Vec<_> = KNOWN
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let extra: Vec<_> = actual
        .iter()
        .filter(|a| !known.contains(&a.as_str()))
        .collect();
    let gone: Vec<_> = known
        .iter()
        .filter(|k| !actual.iter().any(|a| a == *k))
        .collect();
    assert!(
        extra.is_empty() && gone.is_empty(),
        "new deviations: {extra:#?}\nno longer deviating: {gone:#?}"
    );
}
