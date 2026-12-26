use s1post_exchange::xml::parse;

use super::*;

const SCHEMA: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:t="urn:t"
    targetNamespace="urn:t" elementFormDefault="qualified">
  <xs:element name="order" type="t:Order"/>
  <xs:element name="tree" type="t:Node"/>
  <xs:element name="pay" type="t:Payment"/>
  <xs:complexType name="Base">
    <xs:sequence>
      <xs:element name="id" type="xs:int"/>
    </xs:sequence>
    <xs:attribute name="version" type="xs:string" use="required" fixed="2"/>
    <xs:attribute name="note" type="xs:string"/>
  </xs:complexType>
  <xs:complexType name="Order">
    <xs:complexContent>
      <xs:extension base="t:Base">
        <xs:sequence>
          <xs:element name="state" type="t:State"/>
          <xs:element name="code" type="t:Code"/>
          <xs:element name="day" type="xs:date" minOccurs="0"/>
          <xs:element name="line" type="t:Line" maxOccurs="unbounded"/>
          <xs:choice>
            <xs:element name="card" type="xs:string"/>
            <xs:element name="cash" type="xs:boolean"/>
          </xs:choice>
          <xs:element ref="t:tên"/>
          <xs:group ref="t:audit"/>
        </xs:sequence>
      </xs:extension>
    </xs:complexContent>
  </xs:complexType>
  <xs:element name="tên" type="xs:string"/>
  <xs:group name="audit"><xs:sequence><xs:element name="by" type="xs:token" default="ai đó"/></xs:sequence></xs:group>
  <xs:complexType name="Line">
    <xs:simpleContent>
      <xs:extension base="t:Code"><xs:attribute name="qty" type="xs:positiveInteger" use="required"/></xs:extension>
    </xs:simpleContent>
  </xs:complexType>
  <xs:simpleType name="State">
    <xs:restriction base="xs:string"><xs:enumeration value="mới"/><xs:enumeration value="xong"/></xs:restriction>
  </xs:simpleType>
  <xs:simpleType name="Code">
    <xs:restriction base="xs:string"><xs:pattern value="[A-Z]{3}-\d{2}"/></xs:restriction>
  </xs:simpleType>
  <xs:complexType name="Node">
    <xs:sequence><xs:element name="child" type="t:Node" minOccurs="0" maxOccurs="2"/></xs:sequence>
  </xs:complexType>
  <xs:complexType name="Payment" abstract="true"><xs:sequence/></xs:complexType>
  <xs:complexType name="Bank">
    <xs:complexContent><xs:extension base="t:Payment">
      <xs:sequence><xs:element name="iban" type="xs:string"/></xs:sequence>
    </xs:extension></xs:complexContent>
  </xs:complexType>
</xs:schema>"#;

fn sample(schema: &str, root: &str, fill_optional: bool) -> String {
    let document = parse(schema.as_bytes()).unwrap();
    let mut schemas = Schemas::default();
    schemas.add(&document.root, "");
    let mut sampler = Sampler::new(&schemas, fill_optional);
    sampler.shape(&Shape::Element(("urn:t".into(), root.into())));
    sampler.take()
}

#[test]
fn a_sample_follows_the_order_and_the_limits_of_the_schema() {
    assert_eq!(
        sample(SCHEMA, "order", true),
        r#"<ns1:order version="2" note="string">
  <ns1:id>1</ns1:id>
  <ns1:state>mới</ns1:state>
  <ns1:code>AAA-00</ns1:code>
  <!--Không bắt buộc-->
  <ns1:day>2026-01-01</ns1:day>
  <!--Lặp lại được-->
  <ns1:line qty="1">AAA-00</ns1:line>
  <!--Chọn một trong: card, cash-->
  <ns1:card>string</ns1:card>
  <ns1:tên>string</ns1:tên>
  <ns1:by>ai đó</ns1:by>
</ns1:order>
"#
    );
}

#[test]
fn optional_parts_can_be_left_out() {
    let text = sample(SCHEMA, "order", false);
    assert!(!text.contains("day") && !text.contains("note="), "{text}");
    assert!(text.contains("<ns1:line qty=\"1\">"), "{text}");
}

#[test]
fn a_type_that_holds_itself_stops() {
    let text = sample(SCHEMA, "tree", true);
    assert_eq!(text.matches("<ns1:child").count(), 2, "{text}");
    assert!(text.contains("chứa chính nó"), "{text}");
}

#[test]
fn an_abstract_type_is_replaced_by_one_that_extends_it() {
    let text = sample(SCHEMA, "pay", true);
    assert!(text.contains("xsi:type=\"ns1:Bank\""), "{text}");
    assert!(text.contains("<ns1:iban>string</ns1:iban>"), "{text}");
}

#[test]
fn local_elements_of_an_unqualified_schema_have_no_prefix() {
    let schema = SCHEMA.replace(" elementFormDefault=\"qualified\"", "");
    let text = sample(&schema, "order", true);
    assert!(text.starts_with("<ns1:order "), "{text}");
    assert!(text.contains("\n  <id>1</id>"), "{text}");
    // Phần tử toàn cục được nhắc tới thì vẫn có tiền tố.
    assert!(text.contains("<ns1:tên>"), "{text}");
}

#[test]
fn an_encoded_array_names_its_type_once() {
    let schema = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:t="urn:t"
    xmlns:soapenc="http://schemas.xmlsoap.org/soap/encoding/"
    xmlns:wsdl="http://schemas.xmlsoap.org/wsdl/" targetNamespace="urn:t">
  <xs:complexType name="Names">
    <xs:complexContent><xs:restriction base="soapenc:Array">
      <xs:attribute ref="soapenc:arrayType" wsdl:arrayType="xs:string[]"/>
    </xs:restriction></xs:complexContent>
  </xs:complexType>
  <xs:element name="names" type="t:Names"/>
</xs:schema>"#;
    let document = parse(schema.as_bytes()).unwrap();
    let mut schemas = Schemas::default();
    schemas.add(&document.root, "");
    let mut sampler = Sampler::new(&schemas, true);
    sampler.encoded = true;
    sampler.shape(&Shape::Element(("urn:t".into(), "names".into())));
    let text = sampler.take();
    assert_eq!(text.matches(":type=").count(), 2, "{text}");
    assert!(text.contains(":type=\"soapenc:Array\""), "{text}");
    assert!(text.contains("arrayType=\"xsd:string[1]\""), "{text}");
}
