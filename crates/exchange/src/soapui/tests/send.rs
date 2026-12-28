//! What SoapUI does when sending or checking, run for real in the runner against a test server.

use s1post_testkit::{Reply, Server};

use crate::{Bundle, legacy::run_tests::run, testing};

#[path = "../../../tests/fixtures/sha1.rs"]
mod hash;

/// A project with one test case; `extra` goes directly under the project.
fn project(extra: &str, steps: &str) -> Bundle {
    let text = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config">{extra}
<con:testSuite name="S"><con:testCase name="C">{steps}</con:testCase></con:testSuite>
</con:soapui-project>"#
    );
    testing::read("p-soapui-project.xml", text.as_bytes()).unwrap()
}

fn get(name: &str, path: &str, assertions: &str) -> String {
    format!(
        r#"<con:testStep type="httprequest" name="{name}"><con:config method="GET">
<con:endpoint>http://a.test{path}</con:endpoint>{assertions}</con:config></con:testStep>"#
    )
}

fn check(kind: &str, configuration: &str) -> String {
    format!(
        r#"<con:assertion type="{kind}"><con:configuration>{configuration}</con:configuration></con:assertion>"#
    )
}

fn xpath(path: &str, content: &str) -> String {
    check(
        "XPath Match",
        &format!("<path>{path}</path><content>{content}</content>"),
    )
}

fn notes(bundle: &Bundle) -> String {
    let lines: Vec<&str> = bundle.notes.iter().map(|one| one.text.as_str()).collect();
    lines.join("\n")
}

#[tokio::test]
async fn checks_written_for_readyapi_pass_on_a_json_answer() {
    let declare = "declare namespace ns1='http://a.test/x';\n";
    let checks = [
        xpath(
            &format!("{declare}//ns1:Response[1]/ns1:user[1]/ns1:name[1]/text()"),
            "An",
        ),
        xpath(
            &format!("{declare}count(//ns1:Response/ns1:items/ns1:e)"),
            "2",
        ),
        xpath(
            &format!("{declare}exists(//ns1:Response/ns1:none)"),
            "false",
        ),
        check("Response SLA Assertion", "<SLA>60000</SLA>"),
        check(
            "HTTP Header Equals",
            "<Header>X-Kho</Header><Value>hà nội</Value><ignoreCase>true</ignoreCase>",
        ),
        check(
            "HTTP Header Equals",
            "<Header>X-Kho</Header><Value>H.*i</Value><useRegEx>true</useRegEx>",
        ),
    ];
    let transfer = r#"<con:testStep type="transfer" name="T"><con:config><con:transfers>
<con:name>uid</con:name><con:sourceType>ResponseAsXml</con:sourceType><con:sourceStep>Đọc</con:sourceStep>
<con:sourcePath>//Response/user/id</con:sourcePath><con:targetType>uid</con:targetType>
<con:targetStep>#TestCase#</con:targetStep></con:transfers></con:config></con:testStep>"#;
    let steps = [
        get("Đọc", "/a", &checks.concat()),
        transfer.to_owned(),
        get("Theo mã", "/b/${#TestCase#uid}", ""),
        get(
            "Theo đường dẫn",
            "/c/${Đọc#ResponseAsXml#//Response/user/id}",
            "",
        ),
    ];
    let bundle = project("", &steps.concat());
    assert!(
        !notes(&bundle).contains("could not") && !notes(&bundle).contains("cannot"),
        "{}",
        notes(&bundle)
    );
    let server = Server::start();
    let body = r#"{"user":{"name":"An","id":7},"items":[1,2]}"#;
    server.reply("/a", Reply::new(200).header("X-Kho", "Hà Nội").body(body));
    server.reply("/b/7", Reply::new(200));
    server.reply("/c/7", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let failed: Vec<&String> = ran.tests.iter().filter(|t| t.starts_with('-')).collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert_eq!(ran.tests.len(), 6, "{:?}", ran.tests);
    let targets: Vec<String> = server
        .requests()
        .iter()
        .map(|one| one.target().to_owned())
        .collect();
    assert_eq!(targets, ["/a", "/b/7", "/c/7"]);
}

#[test]
fn a_value_of_a_data_source_is_moved_into_a_request() {
    let steps = r#"<con:testStep type="datasource" name="Bảng"><con:config><con:dataSource type="Grid">
<con:configuration><row>&lt;con:entry xmlns:con="c">9&lt;/con:entry></row></con:configuration></con:dataSource>
<con:property>ma</con:property></con:config></con:testStep>
<con:testStep type="transfer" name="T"><con:config><con:transfers><con:sourceType>ma</con:sourceType>
<con:sourceStep>Bảng</con:sourceStep><con:targetType>Request</con:targetType><con:targetStep>Gửi</con:targetStep>
<con:targetPath>$.id</con:targetPath></con:transfers></con:config></con:testStep>
<con:testStep type="httprequest" name="Gửi"><con:config method="POST"><con:endpoint>http://a.test/a</con:endpoint>
<con:request>{"id":0}</con:request></con:config></con:testStep>"#;
    let bundle = project("", steps);
    assert!(
        !notes(&bundle).contains("could not read"),
        "{}",
        notes(&bundle)
    );
    let text = format!("{:?}", bundle.collections);
    assert!(text.contains("pm.variables.get(\\\"ma\\\")"), "{text}");
}

#[tokio::test]
async fn a_called_test_case_runs_in_place_with_what_it_is_given() {
    let login = get("Login", "/login/${#TestCase#user}", "");
    let keep = r#"<con:testStep type="transfer" name="T"><con:config><con:transfers>
<con:sourceType>Response</con:sourceType><con:sourceStep>Login</con:sourceStep><con:sourcePath>$.token</con:sourcePath>
<con:targetType>token</con:targetType><con:targetStep>#TestCase#</con:targetStep><con:type>JSONPATH</con:type></con:transfers></con:config></con:testStep>"#;
    let call = |name: &str, target: &str, value: &str| {
        format!(
            r#"<con:testStep type="calltestcase" name="{name}"><con:config><con:targetTestCase>{target}</con:targetTestCase>
<con:properties><con:property><con:name>user</con:name><con:value>{value}</con:value></con:property></con:properties></con:config></con:testStep>"#
        )
    };
    let text = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config"><con:testSuite name="S">
<con:testCase name="C">{}{}{}</con:testCase>
<con:testCase name="Auth" id="auth" disabled="true"><con:properties>
<con:property><con:name>user</con:name><con:value>khách</con:value></con:property></con:properties>{login}{keep}</con:testCase>
</con:testSuite></con:soapui-project>"#,
        call("Đăng nhập", "auth", "an"),
        get("Dùng", "/use/${Đăng nhập#token}", ""),
        call("Gọi lạc", "không-có", ""),
    );
    let bundle = testing::read("p-soapui-project.xml", text.as_bytes()).unwrap();
    assert!(
        notes(&bundle).contains("test case this step calls was not found"),
        "{}",
        notes(&bundle)
    );
    let server = Server::start();
    server.reply("/login/an", Reply::new(200).body(r#"{"token":"abc"}"#));
    server.reply("/use/abc", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let targets: Vec<String> = (server.requests().iter())
        .map(|one| one.target().to_owned())
        .collect();
    assert_eq!(targets, ["/login/an", "/use/abc"]);
}

#[test]
fn a_test_case_calling_itself_stops_with_a_note() {
    let call = r#"<con:testStep type="calltestcase" name="Lại"><con:config><con:targetTestCase>c</con:targetTestCase></con:config></con:testStep>"#;
    let text = format!(
        r#"<con:soapui-project name="P" xmlns:con="http://eviware.com/soapui/config"><con:testSuite name="S">
<con:testCase name="C" id="c">{}{call}</con:testCase></con:testSuite></con:soapui-project>"#,
        get("Đọc", "/a", ""),
    );
    let bundle = testing::read("p-soapui-project.xml", text.as_bytes()).unwrap();
    assert!(
        notes(&bundle).contains("calls itself"),
        "{}",
        notes(&bundle)
    );
}

#[tokio::test]
async fn common_groovy_expressions_get_a_fresh_value_each_send() {
    let body = "${=String.valueOf(Math.random()).substring( 0, 5 )}|${=(Math.random() * 3).toInteger()}|\
        ${=java.util.UUID.randomUUID()}|${=testCase.name}|${=new Date()}";
    let step = format!(
        r#"<con:testStep type="httprequest" name="Gửi"><con:config method="POST"><con:endpoint>http://a.test/a</con:endpoint>
<con:request>{body}</con:request></con:config></con:testStep>"#
    );
    let bundle = project("", &step);
    assert!(notes(&bundle).contains("${=…}"), "{}", notes(&bundle));
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let sent = server.requests()[0].text();
    let parts: Vec<&str> = sent.split('|').collect();
    assert!(parts[0].starts_with("0.") && parts[0].len() <= 5, "{sent}");
    assert!(["0", "1", "2"].contains(&parts[1]), "{sent}");
    assert_eq!(parts[2].len(), 36, "{sent}");
    assert_eq!(parts[3..], ["C", "${=new Date()}"], "{sent}");
}

#[tokio::test]
async fn a_json_path_kept_in_a_property_is_read_when_the_test_runs() {
    let property = |name: &str, value: &str| {
        format!(
            "<con:property><con:name>{name}</con:name><con:value>{value}</con:value></con:property>"
        )
    };
    let properties = [
        property("nameKey", "$.user.items[1]['code']"),
        property("nameValue", "B-2"),
        property("goneKey", "$.user.none"),
        property("noKey", ""),
        property("manyKey", "$.user.items[*].code"),
    ];
    let checks = [
        check(
            "JsonPath Match",
            "<path>${#Project#nameKey}</path><content>${#Project#nameValue}</content>",
        ),
        check(
            "JsonPath Existence Match",
            "<path>${#Project#goneKey}</path><content>false</content>",
        ),
        check(
            "JsonPath Match",
            "<path>${#Project#noKey}</path><content>x</content>",
        ),
        check(
            "JsonPath Match",
            "<path>${#Project#manyKey}</path><content>x</content>",
        ),
    ];
    let extra = format!("<con:properties>{}</con:properties>", properties.concat());
    let bundle = project(&extra, &get("Đọc", "/a", &checks.concat()));
    assert!(
        !notes(&bundle).contains("could not be converted"),
        "{}",
        notes(&bundle)
    );
    let server = Server::start();
    server.reply(
        "/a",
        Reply::new(200).body(r#"{"user":{"items":[{"code":"A-1"},{"code":"B-2"}]}}"#),
    );
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let failed: Vec<&String> = ran.tests.iter().filter(|t| t.starts_with('-')).collect();
    // A path returning several places cannot be read by the app, so it must fail rather than pass.
    assert_eq!((ran.tests.len(), failed.len()), (3, 1), "{:?}", ran.tests);
    assert!(failed[0].contains("[*]"), "{failed:?}");
}

#[tokio::test]
async fn a_star_means_anything_only_when_the_assertion_allows_wildcards() {
    let matched = |path: &str, content: &str, allow: bool| {
        format!(
            "<path>{path}</path><content>{content}</content><allowWildcards>{allow}</allowWildcards>"
        )
    };
    let checks = [
        check("JsonPath Match", &matched("$.code", "A-*(x)*", true)),
        check("JsonPath Match", &matched("$.code", "*", false)),
        check(
            "JsonPath Match",
            &matched("${#Project#where}", "${#Project#any}", true),
        ),
        check("XPath Match", &matched("//Response/code", "A-*", true)),
    ];
    let properties = "<con:properties><con:property><con:name>where</con:name><con:value>$.code</con:value></con:property>\
        <con:property><con:name>any</con:name><con:value>*(x)*</con:value></con:property></con:properties>";
    let bundle = project(properties, &get("Đọc", "/a", &checks.concat()));
    let server = Server::start();
    server.reply("/a", Reply::new(200).body(r#"{"code":"A-1 (x)\n2"}"#));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let failed: Vec<&String> = ran.tests.iter().filter(|t| t.starts_with('-')).collect();
    assert_eq!((ran.tests.len(), failed.len()), (4, 1), "{:?}", ran.tests);
    assert!(failed[0].contains("is *"), "{failed:?}");
}

#[test]
fn a_result_the_app_cannot_compute_becomes_a_variable_to_fill_in() {
    let steps = [
        r#"<con:testStep type="groovy" name="Sinh mã"><con:config><script>return "x"</script></con:config></con:testStep>"#.to_owned(),
        r#"<con:testStep type="transfer" name="T"><con:config><con:transfers><con:sourceType>result</con:sourceType>
<con:sourceStep>Sinh mã</con:sourceStep><con:targetType>ma</con:targetType><con:targetStep>#TestCase#</con:targetStep>
</con:transfers></con:config></con:testStep>"#
            .to_owned(),
        get("Gửi", "/a/${Sinh mã#result}/${#TestCase#ma}", ""),
    ];
    let bundle = project("", &steps.concat());
    let notes = notes(&bundle);
    assert!(notes.contains("{{Sinh mã_result}}"), "{notes}");
    assert!(!notes.contains("could not read"), "{notes}");
    let written = format!("{:?}", bundle.collections);
    assert!(written.contains("name: \"Sinh mã_result\""), "{written}");
    assert!(
        written.contains("pm.variables.get(\\\"Sinh mã_result\\\")"),
        "{written}"
    );
}

#[tokio::test]
async fn a_data_generator_step_makes_values_the_later_requests_share() {
    let generator = "def generator = { String alphabet, int n ->\n  new Random().with {\n    \
        (1..n).collect { alphabet[ nextInt( alphabet.length() ) ] }.join()\n  }\n}\n\
        log.info 'thử'\n'QE_ ' + generator( (('A'..'Z')+('0'..'9')).join(), 9 ) + '@thu.test'";
    let property = |name: &str, script: &str| {
        format!(
            "<con:property type=\"Script\"><con:configuration><script><![CDATA[{script}]]></script></con:configuration>\
             <con:name>{name}</con:name><con:mode>STEP</con:mode></con:property>"
        )
    };
    let properties = [
        property("ten", generator),
        property(
            "ma",
            "import static java.util.UUID.randomUUID\n\nuuid = randomUUID() as String\nuuid = uuid.toUpperCase()\nreturn uuid",
        ),
        property(
            "luc",
            "def sdf = new java.text.SimpleDateFormat(\"yyyy-MM-dd'T'HH:mm:ss.SSS\")\nreturn sdf.format( new Date()) + 'Z'",
        ),
        property("la", "return context.expand('x')"),
    ];
    let request = |name: &str| {
        format!(
            r#"<con:testStep type="httprequest" name="{name}"><con:config method="POST"><con:endpoint>http://a.test/a</con:endpoint>
<con:request>${{Sinh#ten}}|${{Sinh#ma}}|${{Sinh#luc}}|${{Sinh#la}}</con:request></con:config></con:testStep>"#
        )
    };
    let step = format!(
        r#"<con:testStep type="datagen" name="Sinh"><con:config>{}</con:config></con:testStep>"#,
        properties.concat()
    );
    let bundle = project("", &[step, request("Một"), request("Hai")].concat());
    let notes = notes(&bundle);
    assert!(notes.contains("property \"la\""), "{notes}");
    assert!(notes.contains("{{Sinh_la}}"), "{notes}");
    assert!(!notes.contains("{{Sinh_ten}}"), "{notes}");
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let sent: Vec<String> = server.requests().iter().map(|one| one.text()).collect();
    assert_eq!(sent[0], sent[1]);
    let parts: Vec<&str> = sent[0].split('|').collect();
    let random = parts[0]
        .strip_prefix("QE_ ")
        .and_then(|rest| rest.strip_suffix("@thu.test"))
        .unwrap_or_else(|| panic!("{sent:?}"));
    assert!(
        random.len() == 9
            && random
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
        "{sent:?}"
    );
    assert!(
        parts[1].len() == 36 && parts[1] == parts[1].to_uppercase(),
        "{sent:?}"
    );
    let shape: String = parts[2]
        .chars()
        .map(|c| if c.is_ascii_digit() { '9' } else { c })
        .collect();
    assert_eq!(shape, "9999-99-99T99:99:99.999Z", "{sent:?}");
}

#[tokio::test]
async fn a_groovy_step_that_only_makes_a_value_is_computed_before_sending() {
    let random = "def generator = { String alphabet, int n ->\n new Random().with {\n \
        (1..n).collect { alphabet[ nextInt( alphabet.length() ) ] }.join()\n }\n}\n\n\
        return \"QE \"+generator( ('A'..'Z').join(), 7 )";
    let date = "import java.text.SimpleDateFormat\n \ndef date = new Date()\n\
        sdf = new SimpleDateFormat(\"yyyy-MM-dd\")\nreturn sdf.format(date)";
    let clock = "def generator = {\n long date = System.currentTimeMillis();\n}\n\ngenerator()";
    let groovy = |name: &str, script: &str| {
        format!(
            r#"<con:testStep type="groovy" name="{name}"><con:config><script><![CDATA[{script}]]></script></con:config></con:testStep>"#
        )
    };
    let transfer = r#"<con:testStep type="transfer" name="T"><con:config><con:transfers><con:sourceType>result</con:sourceType>
<con:sourceStep>Ngày</con:sourceStep><con:targetType>ngay</con:targetType><con:targetStep>#TestCase#</con:targetStep>
</con:transfers></con:config></con:testStep>"#;
    let send = r#"<con:testStep type="httprequest" name="Gửi"><con:config method="POST"><con:endpoint>http://a.test/a</con:endpoint>
<con:request>${Tên#result}|${#TestCase#ngay}|${Giờ#result}</con:request></con:config></con:testStep>"#;
    let steps = [
        groovy("Tên", random),
        groovy("Giờ", clock),
        get("Trước", "/a", ""),
        groovy("Ngày", date),
        transfer.to_owned(),
        send.to_owned(),
    ];
    let bundle = project("", &steps.concat());
    let notes = notes(&bundle);
    assert!(!notes.contains("Groovy"), "{notes}");
    assert!(
        !notes.contains("to fill in") && !notes.contains("fill in variable"),
        "{notes}"
    );
    let server = Server::start();
    server.reply("/a", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let sent = server.requests()[1].text();
    let shape: String = sent
        .chars()
        .map(|c| match c {
            '0'..='9' => '9',
            'A'..='Z' => 'A',
            c => c,
        })
        .collect();
    assert_eq!(shape, "AA AAAAAAA|9999-99-99|9999999999999", "{sent}");
}

const ENVELOPE: &str = r#"<con:interface name="I" type="wsdl" soapVersion="1_1">
<con:operation name="ping" action="urn:ping"/></con:interface>"#;

fn soap_step(attributes: &str, inside: &str) -> String {
    format!(
        r#"<con:testStep type="request" name="Gọi"><con:config><con:interface>I</con:interface><con:operation>ping</con:operation>
<con:request name="r" {attributes}><con:endpoint>http://a.test/soap</con:endpoint>
<con:request><![CDATA[<e:Envelope xmlns:e="http://schemas.xmlsoap.org/soap/envelope/"><e:Body/></e:Envelope>]]></con:request>{inside}
</con:request></con:config></con:testStep>"#
    )
}

/// The text between the opening and closing tags of this name.
fn between<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text.find(name).unwrap();
    let rest = &text[start..];
    let rest = &rest[rest.find('>').unwrap() + 1..];
    &rest[..rest.find('<').unwrap()]
}

#[tokio::test]
async fn the_security_header_of_the_project_is_sent_fresh() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    let container = r#"<con:wssContainer><con:outgoing><con:name>out</con:name>
<con:entry type="Timestamp"><con:configuration><timeToLive>60</timeToLive></con:configuration></con:entry>
<con:entry type="Username" username="an" password="Mật-khẩu-9"><con:configuration>
<passwordType>PasswordDigest</passwordType></con:configuration></con:entry>
<con:entry type="Signature" username="k" password=""/></con:outgoing></con:wssContainer>"#;
    let bundle = project(
        &format!("{ENVELOPE}{container}"),
        &soap_step(r#"outgoingWss="out""#, ""),
    );
    assert!(notes(&bundle).contains("Signature"), "{}", notes(&bundle));
    let written = format!("{:?}", bundle.collections);
    assert_eq!(written.matches("Mật-khẩu-9").count(), 1, "{written}");
    let server = Server::start();
    server.reply("/soap", Reply::new(200));
    let ran = run(bundle.collections[0].clone(), &server, vec![]).await;
    assert_eq!(ran.errors, Vec::<String>::new());
    let sent = server.requests()[0].text();
    let nonce = STANDARD.decode(between(&sent, "wsse:Nonce ")).unwrap();
    let created = between(&sent, "wsu:Created>");
    let mut secret = nonce;
    secret.extend(created.as_bytes());
    secret.extend("Mật-khẩu-9".as_bytes());
    assert_eq!(
        between(&sent, "wsse:Password "),
        STANDARD.encode(hash::sha1(&secret)),
        "{sent}"
    );
    assert!(sent.contains("<wsu:Expires>2"), "{sent}");
    for name in ["wsse_created", "wsse_digest", "wsse_nonce"] {
        assert!(
            written.contains(&format!("name: \"{name}\"")),
            "{name}: {written}"
        );
    }
    assert!(!sent.contains("Mật-khẩu-9"), "{sent}");
}

#[tokio::test]
async fn addressing_headers_are_added_when_the_request_asks() {
    let config = r#"<con:wsaConfig version="200508" replyTo="http://a.test/reply"/>"#;
    let bundle = project(ENVELOPE, &soap_step(r#"useWsAddressing="true""#, config));
    let server = Server::start();
    server.reply("/soap", Reply::new(200));
    run(bundle.collections[0].clone(), &server, vec![]).await;
    let sent = server.requests()[0].text();
    for expected in [
        ">urn:ping</wsa:Action>",
        "/soap</wsa:To>",
        ">urn:uuid:",
        "<wsa:Address>http://a.test/reply</wsa:Address></wsa:ReplyTo>",
    ] {
        assert!(sent.contains(expected), "{expected}: {sent}");
    }
    assert!(!sent.contains("{{"), "{sent}");
}
