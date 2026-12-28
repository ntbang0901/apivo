use s1post_exchange::{Alone, Bundle};
use s1post_store::{Doc, RequestDoc, Tree};
use serde_json::{Value, json};

use crate::{collection::tests::import_with, testing::Folder};

const KHO: &str = include_str!("../../tests/fixtures/wsdl/warehouse.wsdl");
const TYPES: &str = include_str!("../../tests/fixtures/wsdl/xsd/types.xsd");
const MA: &str = include_str!("../../tests/fixtures/wsdl/xsd/codes.xsd");
const RPC: &str = include_str!("../../tests/fixtures/wsdl/rpc.wsdl");
const HAI: &str = include_str!("../../tests/fixtures/wsdl/wsdl2.wsdl");

fn warehouse() -> Folder {
    Folder::new(&[
        ("warehouse.wsdl", KHO),
        ("xsd/types.xsd", TYPES),
        ("xsd/codes.xsd", MA),
    ])
}

fn import(folder: &Folder, main: &str, options: Value) -> Bundle {
    import_with(folder, main, options)
}

fn requests(tree: &Tree) -> Vec<&RequestDoc> {
    let mut found = vec![];
    for child in &tree.children {
        found.extend(requests(child));
    }
    if let Doc::Request(doc) = tree.doc.as_ref() {
        found.push(doc);
    }
    found
}

fn variables(bundle: &Bundle) -> Vec<(String, String)> {
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    doc.variables
        .iter()
        .map(|one| {
            let value = one.value.as_ref().and_then(Value::as_str);
            (one.name.clone(), value.unwrap_or_default().to_owned())
        })
        .collect()
}

fn header<'a>(doc: &'a RequestDoc, name: &str) -> Option<&'a str> {
    let found = doc.headers.iter().find(|one| one.name == name)?;
    found.value.as_deref()
}

fn notes(bundle: &Bundle) -> String {
    let texts: Vec<&str> = bundle.notes.iter().map(|note| note.text.as_str()).collect();
    texts.join("\n")
}

#[test]
fn a_service_becomes_one_request_per_operation_with_its_envelope() {
    let bundle = import(&warehouse(), "warehouse.wsdl", json!({}));
    let collection = &bundle.collections[0];
    assert_eq!(collection.doc.name(), "KhoService");
    let folders: Vec<&str> = collection
        .children
        .iter()
        .map(|one| one.doc.name())
        .collect();
    assert_eq!(folders, ["Soap"]);
    assert_eq!(
        variables(&bundle),
        [("baseUrl".into(), "http://kho.example:8080".into())]
    );
    let request = requests(collection)[0];
    assert_eq!(request.name, "TraCuu");
    assert_eq!(request.method, "POST");
    assert_eq!(request.url, "{{baseUrl}}/ws/kho");
    assert_eq!(request.description, "Tra một mã hàng.");
    assert_eq!(
        header(request, "Content-Type"),
        Some("text/xml; charset=utf-8")
    );
    assert_eq!(header(request, "SOAPAction"), Some("\"urn:kho/TraCuu\""));
    assert_eq!(
        request.body.text,
        r#"<soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/" xmlns:tns="urn:kho">
  <soapenv:Header>
    <tns:Phien>string</tns:Phien>
  </soapenv:Header>
  <soapenv:Body>
    <tns:TraCuu>
      <ma>SP-0000</ma>
      <!--Optional-->
      <kho>string</kho>
    </tns:TraCuu>
  </soapenv:Body>
</soapenv:Envelope>
"#
    );
    let notes = notes(&bundle);
    assert!(notes.contains("Port Get does not use SOAP"), "{notes}");
    assert!(notes.contains("SOAP 1.1 and 1.2"), "{notes}");
}

#[test]
fn security_and_addressing_asked_by_policy_are_put_in_the_envelope() {
    let policy = r#"<wsp:Policy xmlns:wsp="http://www.w3.org/ns/ws-policy" xmlns:sp="urn:sp" xmlns:wsaw="urn:wsaw">
<sp:IncludeTimestamp/><sp:SupportingTokens><sp:UsernameToken><sp:HashPassword/></sp:UsernameToken></sp:SupportingTokens>
<wsaw:UsingAddressing/></wsp:Policy>
  <wsdl:service"#;
    let text: &'static str = KHO.replacen("<wsdl:service", policy, 1).leak();
    let folder = Folder::new(&[
        ("warehouse.wsdl", text),
        ("xsd/types.xsd", TYPES),
        ("xsd/codes.xsd", MA),
    ]);
    let bundle = import(&folder, "warehouse.wsdl", json!({}));
    let request = requests(&bundle.collections[0])[0];
    let body = &request.body.text;
    for expected in [
        "<wsse:Username>{{username}}</wsse:Username>",
        "#PasswordDigest\">{{wsse_digest}}<",
        "<wsu:Expires>{{wsse_expires}}</wsu:Expires>",
        ">urn:kho/TraCuu</wsa:Action>",
        ">{{baseUrl}}/ws/kho</wsa:To>",
        ">urn:uuid:{{$guid}}</wsa:MessageID>",
        "<tns:Phien>",
    ] {
        assert!(body.contains(expected), "{expected}: {body}");
    }
    s1post_exchange::xml::parse(body.as_bytes()).unwrap();
    assert!(request.scripts.before_request.contains("CryptoJS"));
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let password = doc
        .variables
        .iter()
        .find(|one| one.name == "password")
        .unwrap();
    assert!(password.secret);
    // Variables the script sets before sending are declared too, so the body does not flag them as missing.
    for name in ["wsse_created", "wsse_expires", "wsse_digest", "wsse_nonce"] {
        assert!(doc.variables.iter().any(|one| one.name == name), "{name}");
    }
    assert!(
        notes(&bundle).contains("fill in the username and password"),
        "{}",
        notes(&bundle)
    );
}

#[test]
fn a_policy_applies_only_to_the_binding_that_names_it() {
    let policies = r##"<wsp:Policy wsu:Id="Dang" xmlns:wsp="http://www.w3.org/ns/ws-policy" xmlns:sp="urn:sp" xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">
<sp:SupportingTokens><sp:UsernameToken/></sp:SupportingTokens></wsp:Policy>
  <wsp:Policy xml:id="Khac" xmlns:wsp="http://www.w3.org/ns/ws-policy" xmlns:sp="urn:sp"><sp:X509Token/></wsp:Policy>
  <wsdl:service"##;
    let named = r##"<wsdl:binding name="KhoSoap" type="tns:KhoPort"><wsp:PolicyReference xmlns:wsp="http://www.w3.org/ns/ws-policy" URI="#Dang"/>"##;
    let text: &'static str = KHO
        .replacen("<wsdl:service", policies, 1)
        .replacen(
            r#"<wsdl:binding name="KhoSoap" type="tns:KhoPort">"#,
            named,
            1,
        )
        .leak();
    let folder = Folder::new(&[
        ("warehouse.wsdl", text),
        ("xsd/types.xsd", TYPES),
        ("xsd/codes.xsd", MA),
    ]);
    let secured = import(&folder, "warehouse.wsdl", json!({}));
    let body = &requests(&secured.collections[0])[0].body.text;
    assert!(body.contains("wsse:UsernameToken"), "{body}");
    assert!(
        !notes(&secured).contains("certificate"),
        "{}",
        notes(&secured)
    );

    let open = import(&folder, "warehouse.wsdl", json!({ "soapVersion": "1.2" }));
    let body = &requests(&open.collections[0])[0].body.text;
    assert!(!body.contains("wsse:"), "{body}");
    assert!(!notes(&open).contains("username"), "{}", notes(&open));
    let Doc::Collection(doc) = open.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    assert!(doc.variables.iter().all(|one| one.name != "password"));
}

#[test]
fn a_certificate_policy_is_left_to_the_user() {
    let policy = r#"<wsp:Policy xmlns:wsp="http://www.w3.org/ns/ws-policy" xmlns:sp="urn:sp">
<sp:X509Token/></wsp:Policy>
  <wsdl:service"#;
    let text: &'static str = KHO.replacen("<wsdl:service", policy, 1).leak();
    let folder = Folder::new(&[
        ("warehouse.wsdl", text),
        ("xsd/types.xsd", TYPES),
        ("xsd/codes.xsd", MA),
    ]);
    let bundle = import(&folder, "warehouse.wsdl", json!({}));
    assert!(
        !requests(&bundle.collections[0])[0]
            .body
            .text
            .contains("wsse:Security")
    );
    assert!(notes(&bundle).contains("certificate"), "{}", notes(&bundle));
}

#[test]
fn the_response_and_the_faults_become_examples_with_schema_files_from_elsewhere() {
    let bundle = import(&warehouse(), "warehouse.wsdl", json!({}));
    let request = requests(&bundle.collections[0])[0];
    let names: Vec<&str> = request
        .examples
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, ["Sample response", "Fault LoiHang"]);
    let ok = &request.examples[0].response;
    assert_eq!(ok.status, 200);
    assert!(ok.body.contains("<k:hang>"), "{}", ok.body);
    assert!(ok.body.contains("xmlns:k=\"urn:kho:types\""), "{}", ok.body);
    assert!(ok.body.contains("<k:ton>1</k:ton>"), "{}", ok.body);
    assert!(ok.body.contains("<!--Repeatable-->"), "{}", ok.body);
    let fault = &request.examples[1].response;
    assert_eq!(fault.status, 500);
    assert!(
        fault.body.contains("<faultstring>LoiHang</faultstring>"),
        "{}",
        fault.body
    );
    assert!(fault.body.contains("<lyDo>string</lyDo>"), "{}", fault.body);
}

#[test]
fn the_user_picks_the_soap_version_and_optional_parts() {
    let options = json!({ "soapVersion": "1.2", "optionalElements": false, "examples": false });
    let bundle = import(&warehouse(), "warehouse.wsdl", options);
    let request = requests(&bundle.collections[0])[0];
    assert_eq!(request.url, "{{baseUrl}}/ws/kho12");
    assert_eq!(
        header(request, "Content-Type"),
        Some("application/soap+xml; charset=utf-8; action=\"urn:kho/TraCuu\"")
    );
    assert_eq!(header(request, "SOAPAction"), None);
    assert!(
        request
            .body
            .text
            .contains("http://www.w3.org/2003/05/soap-envelope")
    );
    assert!(!request.body.text.contains("kho>"), "{}", request.body.text);
    assert!(request.examples.is_empty());
}

#[test]
fn rpc_wraps_its_parameters_and_encoded_also_names_their_types() {
    let folder = Folder::new(&[("rpc.wsdl", RPC)]);
    let bundle = import(&folder, "rpc.wsdl", json!({}));
    let all = requests(&bundle.collections[0]);
    let body = |name: &str| {
        let found = all.iter().find(|one| one.name == name).unwrap();
        found.body.text.clone()
    };
    assert!(
        body("add").contains("xmlns:ns1=\"urn:calc:rpc\""),
        "{}",
        body("add")
    );
    assert!(
        body("add").contains("<ns1:add>\n      <a>1</a>\n      <b>1</b>"),
        "{}",
        body("add")
    );
    let sum = body("sum");
    assert!(sum.contains("soapenv:encodingStyle="), "{sum}");
    assert!(sum.contains("xsi:type=\"soapenc:Array\""), "{sum}");
    assert!(sum.contains("soapenc:arrayType=\"xsd:int[1]\""), "{sum}");
    assert!(sum.contains("<item xsi:type=\"xsd:int\">1</item>"), "{sum}");
    s1post_exchange::xml::parse(sum.as_bytes()).unwrap();
    let ping = all.iter().find(|one| one.name == "ping").unwrap();
    assert_eq!(header(ping, "SOAPAction"), Some("\"ping\""));
    assert!(ping.examples.is_empty());
    assert_eq!(ping.url, "{{baseUrl}}");
    assert_eq!(variables(&bundle)[0].1, "REPLACE_WITH_URL");
}

#[test]
fn wsdl_2_0_is_read_too() {
    let folder = Folder::new(&[("wsdl2.wsdl", HAI)]);
    let bundle = import(&folder, "wsdl2.wsdl", json!({}));
    assert_eq!(bundle.collections[0].doc.name(), "ChaoService");
    let all = requests(&bundle.collections[0]);
    let names: Vec<&str> = all.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["song", "chaoHoi"]);
    let request = all[1];
    assert_eq!(request.url, "{{baseUrl}}/soap");
    assert_eq!(request.params[0].name, "v");
    assert!(
        header(request, "Content-Type")
            .unwrap()
            .contains("urn:two/chao")
    );
    assert!(
        request.body.text.contains("<tns:ai>string</tns:ai>"),
        "{}",
        request.body.text
    );
    assert_eq!(request.examples.len(), 2);
}

#[test]
fn a_missing_schema_is_a_note_and_the_rest_is_still_imported() {
    let folder = Folder::new(&[("warehouse.wsdl", KHO)]);
    let bundle = import(&folder, "warehouse.wsdl", json!({}));
    let notes = notes(&bundle);
    assert!(notes.contains("Could not read xsd/types.xsd"), "{notes}");
    assert!(
        requests(&bundle.collections[0])[0]
            .body
            .text
            .contains("<ma>")
    );
}

#[test]
fn credentials_in_the_service_address_become_secret_variables() {
    let address = "http://ann:Kín-1@kho.test/ws?apiKey=k-91";
    let text = RPC.replace("REPLACE_WITH_URL", address);
    let bundle = import(&Folder::new(&[("rpc.wsdl", &text)]), "rpc.wsdl", json!({}));
    let request = requests(&bundle.collections[0])[0];
    assert_eq!(request.url, "{{baseUrl}}/ws");
    assert_eq!(
        request.params.last().unwrap().value,
        Some("{{apiKey}}".into())
    );
    let auth = request.auth.as_ref().unwrap();
    assert_eq!(auth.params["username"], "ann");
    assert_eq!(auth.params["password"], "{{password}}");
    let Doc::Collection(doc) = bundle.collections[0].doc.as_ref() else {
        panic!("expected a collection");
    };
    let secrets = doc.variables.iter().filter(|one| one.secret).count();
    assert_eq!(secrets, 2, "{:?}", doc.variables);
    let notes = notes(&bundle);
    assert!(
        notes.contains("{{apiKey}}") && !notes.contains("k-91"),
        "{notes}"
    );
}

#[test]
fn files_that_import_each_other_are_read_once() {
    let back = r#"<wsdl:definitions xmlns:wsdl="http://schemas.xmlsoap.org/wsdl/"><wsdl:import namespace="urn:x" location="rpc.wsdl"/></wsdl:definitions>"#;
    let import_back = r#"<import namespace="urn:x" location="back.wsdl"/><types>"#;
    let text = RPC.replace("<types>", import_back);
    let alone = import(&Folder::new(&[("rpc.wsdl", RPC)]), "rpc.wsdl", json!({}));
    let folder = Folder::new(&[("rpc.wsdl", &text), ("back.wsdl", back)]);
    let bundle = import(&folder, "rpc.wsdl", json!({}));
    assert_eq!(notes(&bundle), notes(&alone));
    assert_eq!(
        requests(&bundle.collections[0]).len(),
        requests(&alone.collections[0]).len()
    );
}

#[test]
fn pasted_text_that_mentions_web_files_says_how_to_get_them() {
    let text = KHO.replace("xsd/types.xsd", "http://kho.example/types.xsd");
    let folder = Folder::new(&[("warehouse.wsdl", &text)]);
    let bundle = import(&folder, "warehouse.wsdl", json!({}));
    assert!(
        notes(&bundle).contains("Paste the address of the description file"),
        "{}",
        notes(&bundle)
    );
}

#[test]
fn a_broken_file_names_the_line() {
    let source = s1post_exchange::Source {
        name: "a.wsdl",
        bytes: b"<definitions xmlns='http://schemas.xmlsoap.org/wsdl/'>\n  <types>\n",
    };
    let format = crate::formats()
        .iter()
        .find(|one| one.recognizes(&source))
        .unwrap();
    assert_eq!(format.id(), "wsdl");
    let options = serde_json::Map::new();
    let chosen = s1post_exchange::Chosen::new(format.options(), &options);
    let error = format.read(&source, &chosen, &Alone).unwrap_err();
    assert_eq!(error.at, Some((2, 3)));
}
