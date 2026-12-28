//! Sample SOAP envelopes for requests, responses and faults.

use super::model::{Fault, Message, Operation, Part, PartContent, Soap};
use crate::xsd::{SOAP_ENCODING, Sampler, Schemas, Shape};

/// Ready indentation for content inside `Header` and `Body`.
const INSIDE: usize = 2;

pub struct Envelopes<'s, 'a> {
    pub schemas: &'s Schemas<'a>,
    pub prefixes: &'s [(String, String)],
    pub fill_optional: bool,
    pub soap: Soap,
}

impl Envelopes<'_, '_> {
    /// `first` are the lines at the top of `Header`, before what the message declares.
    pub fn request(&self, operation: &Operation, first: &str) -> String {
        self.message(operation, &operation.input, &operation.name, first)
    }

    pub fn response(&self, operation: &Operation, output: &Message) -> String {
        self.message(
            operation,
            output,
            &format!("{}Response", operation.name),
            "",
        )
    }

    fn sampler(&self, encoded: bool) -> Sampler<'_, '_> {
        let mut sampler = Sampler::new(self.schemas, self.fill_optional);
        for (prefix, namespace) in self.prefixes {
            sampler.prefixes.prefer(namespace, prefix);
        }
        sampler.encoded = encoded;
        sampler
    }

    fn message(
        &self,
        operation: &Operation,
        message: &Message,
        wrapper: &str,
        first: &str,
    ) -> String {
        let mut sampler = self.sampler(operation.encoded);
        sampler.start(INSIDE);
        for part in &message.headers {
            write_part(&mut sampler, part);
        }
        let header = format!("{first}{}", sampler.take());
        sampler.start(INSIDE);
        if operation.rpc {
            let tag = sampler.prefixes.qualified(&message.namespace, wrapper);
            let style = if operation.encoded {
                format!(" soapenv:encodingStyle=\"{SOAP_ENCODING}\"")
            } else {
                String::new()
            };
            sampler.open(&tag, &style);
            for part in &message.body {
                write_part(&mut sampler, part);
            }
            sampler.close(&tag);
        } else {
            for part in &message.body {
                write_part(&mut sampler, part);
            }
        }
        let body = sampler.take();
        self.wrap(&sampler, &header, &body)
    }

    pub fn fault(&self, operation: &Operation, fault: &Fault) -> String {
        let mut sampler = self.sampler(operation.encoded);
        sampler.start(INSIDE);
        sampler.open("soapenv:Fault", "");
        let detail = match self.soap {
            Soap::V11 => {
                sampler.leaf("faultcode", "", "soapenv:Server");
                sampler.leaf("faultstring", "", &fault.name);
                "detail"
            }
            Soap::V12 => {
                sampler.open("soapenv:Code", "");
                sampler.leaf("soapenv:Value", "", "soapenv:Receiver");
                sampler.close("soapenv:Code");
                sampler.open("soapenv:Reason", "");
                sampler.leaf("soapenv:Text", " xml:lang=\"vi\"", &fault.name);
                sampler.close("soapenv:Reason");
                "soapenv:Detail"
            }
        };
        sampler.open(detail, "");
        for part in &fault.parts {
            write_part(&mut sampler, part);
        }
        sampler.close(detail);
        sampler.close("soapenv:Fault");
        let body = sampler.take();
        self.wrap(&sampler, "", &body)
    }

    fn wrap(&self, sampler: &Sampler, header: &str, body: &str) -> String {
        let header = if header.is_empty() {
            "  <soapenv:Header/>\n".to_owned()
        } else {
            format!("  <soapenv:Header>\n{header}  </soapenv:Header>\n")
        };
        format!(
            "<soapenv:Envelope xmlns:soapenv=\"{}\"{}>\n{header}  <soapenv:Body>\n{body}  \
             </soapenv:Body>\n</soapenv:Envelope>\n",
            self.soap.envelope(),
            sampler.prefixes.declarations(),
        )
    }
}

fn write_part(sampler: &mut Sampler, part: &Part) {
    let shape = match &part.content {
        PartContent::Element(name) => Shape::Element(name.clone()),
        PartContent::Type(kind) => Shape::Typed {
            tag: part.name.clone(),
            kind: kind.clone(),
        },
    };
    sampler.shape(&shape);
}
