use s1post_inspect::xml::pretty;

fn nice(text: &str) -> String {
    pretty(text, "  ").unwrap()
}

#[test]
fn nested_tags_get_one_line_each() {
    assert_eq!(
        nice("<?xml version=\"1.0\"?><shop><book id='1'><title>Số đỏ</title><out/></book></shop>"),
        "<?xml version=\"1.0\"?>\n<shop>\n  <book id='1'>\n    <title>Số đỏ</title>\n    <out/>\n  </book>\n</shop>"
    );
}

#[test]
fn text_is_never_touched() {
    for text in [
        "<p>một <b>hai</b>  ba\n</p>",
        "<a><![CDATA[ <x> & ]]></a>",
        "<a> </a>",
        "<a></a>",
        "<a>&amp;<b/></a>",
        "<a xml:space=\"preserve\"> <b/> </a>",
    ] {
        assert_eq!(nice(text), text);
    }
}

#[test]
fn comments_and_attributes_survive() {
    assert_eq!(
        nice("<!DOCTYPE a><a  x = \"1\"\n y='>'><!-- ghi\nchú --><b/></a>"),
        "<!DOCTYPE a>\n<a  x = \"1\"\n y='>'>\n  <!-- ghi\nchú -->\n  <b/>\n</a>"
    );
}

#[test]
fn formatting_twice_changes_nothing() {
    let once = nice("<a>\n\n<b>\t<c/></b> <d>x</d></a>");
    assert_eq!(once, "<a>\n  <b>\n    <c/>\n  </b>\n  <d>x</d>\n</a>");
    assert_eq!(nice(&once), once);
}

#[test]
fn problems_point_at_the_place() {
    let problem = |text: &str| {
        let problem = pretty(text, "  ").unwrap_err();
        (problem.line, problem.column, problem.message)
    };
    assert_eq!(
        problem("<a>\n  <é></b></a>"),
        (2, 6, "</é> is expected first, but found </b>".into())
    );
    assert_eq!(
        problem("<a><b></b>"),
        (1, 1, "this tag is never closed".into())
    );
    assert_eq!(
        problem("<a/>chữ"),
        (1, 5, "text outside of any element".into())
    );
    assert_eq!(problem("<a><b").0, 1);
}

#[test]
fn deep_nesting_does_not_fill_the_memory_with_spaces() {
    let depth = 5000;
    let text = "<a>".repeat(depth) + &"</a>".repeat(depth);
    assert!(nice(&text).len() < 3_000_000);
}

#[test]
fn deep_nesting_does_not_use_the_stack() {
    let depth = 50_000;
    let text = "<a>".repeat(depth) + &"</a>".repeat(depth);
    assert!(pretty(&text, "").unwrap().starts_with("<a>\n<a>"));
}
