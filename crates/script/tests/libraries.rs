//! What scripts get from the bundled libraries, on input the reference results do not cover. The expected values are
//! those of the versions first shipped: a newer library that answers differently would change what old scripts do.

mod support;

use std::time::Duration;

use support::{FakeHost, error_of, run, run_with, script};

async fn printed_by(source: &str) -> String {
    let (outcome, host) = run(source).await;
    assert_eq!(error_of(&outcome), "");
    host.printed()
}

#[tokio::test]
async fn a_fragment_has_no_first_or_last_among_its_top_level_nodes() {
    let source = "const $ = require('cheerio').load('<li>1</li><li>2</li>');
        console.log($('li:first-child').text(), $('li:last-child').text(), $('li:only-of-type').length);";
    assert_eq!(printed_by(source).await, "12 12 2");
}

#[tokio::test]
async fn contains_reads_across_a_line_break_element() {
    let source = "const $ = require('cheerio').load('<p>chữ<br>Việt</p>');
        console.log($('p:contains(chữViệt)').length);";
    assert_eq!(printed_by(source).await, "1");
}

#[tokio::test]
async fn loose_nth_formulas_are_still_accepted() {
    let source = "const $ = require('cheerio').load('<ul><li>a</li><li>b</li><li>c</li></ul>');
        const pick = (formula) => $(`li:nth-child(${formula})`).text() || '-';
        console.log(['2', ' + 2', '-n+ 2', '2n + 1', ' ', 'ODD'].map(pick).join(' '));
        try { pick(' 2X  n '); } catch (e) { console.log(String(e), e instanceof SyntaxError); }";
    assert_eq!(
        printed_by(source).await,
        "b b ab ac - ac\nSyntaxError: n-th rule couldn't be parsed ('2x  n') true"
    );
}

#[tokio::test]
async fn a_query_keeps_document_order_and_counts_nested_matches_once() {
    let source = "const $ = require('cheerio').load('<div id=a><div id=b><i>1</i></div></div><div id=c><i>2</i></div>');
        const [a, b, c] = ['#a', '#b', '#c'].map((id) => $(id)[0]);
        for (const nodes of [[c, b, a], [b, b], [a, c, a], [b, c]]) console.log($(nodes).find('i').text());";
    assert_eq!(printed_by(source).await, "21\n1\n12\n12");
}

#[tokio::test]
async fn a_document_with_very_many_elements_does_not_stall_a_query() {
    let mut slow = script(
        "const { load } = require('cheerio');
         console.log(load('<ul>' + '<li>a</li>'.repeat(60000) + '</ul>')('li').length);
         const deep = load('<div>'.repeat(300) + '<p><i>a</i></p>'.repeat(5000));
         console.log(deep('p').find('i').length);",
    );
    slow.timeout = Some(Duration::from_secs(10));
    let (outcome, host) = run_with(slow, FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "60000\n5000");
}

#[tokio::test]
async fn auto_parse_turns_whole_numbers_into_numbers() {
    let source = "const parse = require('csv-parse/lib/sync');
        console.log(JSON.stringify(parse('0,7,-12,+3,007,1.5,9007199254740993,1e3,x1,', { auto_parse: true })));";
    assert_eq!(
        printed_by(source).await,
        r#"[[0,7,-12,3,7,1.5,9007199254740992,1000,"x1",""]]"#
    );
}

#[tokio::test]
async fn a_long_run_of_digits_does_not_stall_auto_parse() {
    let mut slow = script(
        "const parse = require('csv-parse/lib/sync');
         console.log(parse('1'.repeat(100000) + 'x', { auto_parse: true })[0][0].length);",
    );
    slow.timeout = Some(Duration::from_secs(5));
    let (outcome, host) = run_with(slow, FakeHost::default()).await;
    assert_eq!(error_of(&outcome), "");
    assert_eq!(host.printed(), "100001");
}

#[tokio::test]
async fn hostile_documents_and_selectors_fail_only_the_script_that_reads_them() {
    let source = "const cheerio = require('cheerio');
        const fails = (work) => { try { work(); return false; } catch (e) { return e.name === 'RangeError'; } };
        console.log(fails(() => cheerio.load('<div>'.repeat(100000)).text()));
        console.log(fails(() => cheerio.load('<p></p>')(':not('.repeat(50000) + 'p' + ')'.repeat(50000))));
        console.log(cheerio.load('<p>ok</p>')('p').text());";
    assert_eq!(printed_by(source).await, "true\ntrue\nok");
}

/// Several libraries are flagged for reading paths or prototypes from a name; a script has neither to reach.
#[tokio::test]
async fn names_from_a_response_reach_neither_files_nor_prototypes() {
    let source = "const moment = require('moment');
        console.log(moment.locale('../../../etc/passwd'), moment.locale());
        const parse = require('csv-parse/lib/sync');
        const rows = parse('__proto__,a\\n1,2', { columns: true });
        console.log(Object.keys(rows[0]).join(), ({}).a);
        parse('k,v\\n__proto__,2', { columns: true, objname: 'k' });
        console.log(({}).v);";
    assert_eq!(printed_by(source).await, "en en\na undefined\nundefined");
}

#[tokio::test]
async fn merging_a_response_with_the_old_lodash_changes_no_other_object() {
    for call in [
        "_.merge({}, JSON.parse('{\"__proto__\":{\"header\":1}}'))",
        "_.merge({ a: {} }, JSON.parse('{\"a\":{\"__proto__\":{\"header\":1}}}'))",
        "_.defaultsDeep({}, JSON.parse('{\"__proto__\":{\"header\":1}}'))",
        "_.defaultsDeep({}, JSON.parse('{\"constructor\":{\"prototype\":{\"header\":1}}}'))",
        "_.set({}, '__proto__.header', 1)",
        "_.set({}, 'constructor.prototype.header', 1)",
        "_.set({}, ['a', '__proto__', 'header'], 1)",
    ] {
        let source = format!("{call}; console.log(typeof ({{}}).header);");
        assert_eq!(printed_by(&source).await, "undefined", "{call}");
    }
}

#[tokio::test]
async fn the_old_lodash_still_merges_everything_else() {
    let source = "const show = (value) => console.log(JSON.stringify(value));
        show(_.VERSION);
        show(_.merge({ a: { b: [1, 2] }, c: 1 }, { a: { b: [3], d: 'chữ' } }, { c: null, constructor: { x: 1 } }));
        show(_.merge({ prototype: { a: 1 } }, { prototype: { b: 2 } }));
        show(_.defaultsDeep({ a: { b: 1 } }, { a: { b: 2, c: 3 }, constructor: { x: 1 } }));
        show(_.set({}, 'a[0].constructor', 1));
        show(_.set({ prototype: {} }, 'prototype.x', 1));";
    assert_eq!(
        printed_by(source).await,
        r#""3.10.1"
{"a":{"b":[3,2],"d":"chữ"},"c":null,"constructor":{"x":1}}
{"prototype":{"a":1,"b":2}}
{"a":{"b":1,"c":3}}
{"a":[{"constructor":1}]}
{"prototype":{"x":1}}"#
    );
}
