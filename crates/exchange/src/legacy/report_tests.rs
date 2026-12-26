use crate::{Bundle, check_scripts, testing};

fn project(steps: &str) -> Bundle {
    let text = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config">
<con:testSuite name="Bộ"><con:testCase name="Ca">{steps}</con:testCase></con:testSuite></con:soapui-project>"#
    );
    testing::read("p-soapui-project.xml", text.as_bytes()).unwrap()
}

fn step(name: &str, header: &str, body: &str, assertion: &str) -> String {
    format!(
        r#"<con:testStep type="httprequest" name="{name}"><con:config method="POST"><con:endpoint>http://a.test/x</con:endpoint>
<con:settings><con:setting id="x@request-headers">&lt;xml-fragment>&lt;entry key="Authorization" value="{header}"/>&lt;/xml-fragment></con:setting></con:settings>
<con:request>{body}</con:request>{assertion}</con:config></con:testStep>"#
    )
}

#[test]
fn every_place_that_had_a_credential_written_in_is_named() {
    let steps = step("Một", "Bearer tok-en-123", r#"{"password":"Kín-123"}"#, "")
        + &step("Hai", "Bearer tok-en-123", "{}", "");
    let bundle = project(&steps);
    let at = |place: &str| {
        let found = bundle.notes.iter().filter(|note| note.place == place);
        found
            .map(|note| note.text.clone())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let first = at("Bộ / Ca / Một");
    for expected in ["header Authorization", "body", "{{token}}", "{{password}}"] {
        assert!(first.contains(expected), "{expected}: {first}");
    }
    let second = at("Bộ / Ca / Hai");
    assert!(
        second.contains("{{token}}") && !second.contains("body"),
        "{second}"
    );
    let all = format!("{:?}", bundle.notes);
    assert!(
        !all.contains("tok-en-123") && !all.contains("Kín-123"),
        "{all}"
    );
}

#[test]
fn a_plan_with_many_tokens_gets_a_note_short_enough_to_read() {
    let steps: String = (0..40)
        .map(|at| {
            step(
                &format!("Bước {at}"),
                &format!("Bearer tok-en-{at}"),
                "{}",
                "",
            )
        })
        .collect();
    let bundle = project(&steps);
    let note = bundle.notes.iter().find(|note| note.place.is_empty());
    let text = &note.unwrap().text;
    assert!(text.contains("{{token_10}} và 30 tên khác"), "{text}");
    assert!(!text.contains("{{token_11}}"), "{text}");
}

#[test]
fn a_script_that_cannot_work_is_flagged_where_it_is() {
    let assertion = r#"<con:assertion type="Simple Contains"><con:configuration><token>${=new Date()}</token></con:configuration></con:assertion>"#;
    let bundle = project(&step("Một", "", "{}", assertion));
    let flagged = check_scripts(&bundle.collections[0]);
    assert_eq!(flagged.len(), 1, "{flagged:?}");
    assert_eq!(flagged[0].place, "Bộ / Ca / Một");
    assert!(flagged[0].text.contains("Groovy"), "{flagged:?}");
    assert!(bundle.notes.contains(&flagged[0]), "{:?}", bundle.notes);
    let clean = project(&step("Một", "", "{}", ""));
    assert_eq!(check_scripts(&clean.collections[0]), []);
}
