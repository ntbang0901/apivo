use s1post_store::{Field, RequestDoc};

use super::{Builder, Folders, Target, address::Address, param, text};
use crate::{
    model::{Operation, Param, Place, essence, is_json},
    schema::Side,
};

impl<'a> Builder<'_, 'a> {
    pub(super) fn request(
        &mut self,
        operation: &Operation<'a>,
        id: &str,
        target: Target,
    ) -> RequestDoc {
        let Address {
            url,
            path_params,
            mut params,
        } = self.address_of(operation, id, target);
        let access = match target {
            Target::Api => self.access_of(operation, id),
            _ => self.no_access(),
        };
        let body = operation.body.as_ref().map(|body| self.body(body));
        let body = body.unwrap_or_default();

        let mut headers = vec![];
        let mut cookies = access.cookies;
        let mut spare_cookies = vec![];
        let mut accept = None;
        for one in &operation.params {
            match one.place {
                Place::Path => {}
                Place::Query => params.extend(self.rows(one, &self.param_value(one))),
                Place::QueryString => params.extend(self.whole_query(one)),
                Place::Cookie => {
                    let value = self.param_value(one);
                    for (name, value) in param::pairs(one, &value) {
                        let is_on = one.is_required || self.settings.optional;
                        let list = if is_on {
                            &mut cookies
                        } else {
                            &mut spare_cookies
                        };
                        list.push((name, value, self.describe(one)));
                    }
                }
                Place::Header => match one.name.to_ascii_lowercase().as_str() {
                    "content-type" => {}
                    "accept" => accept = self.written_accept(one),
                    "authorization" if access.covers_authorization => {}
                    _ => {
                        let value = param::spread(one, &self.param_value(one));
                        headers.push(Field {
                            description: self.describe(one),
                            enabled: one.is_required || self.settings.optional,
                            ..Field::new(one.name, value)
                        });
                    }
                },
            }
        }
        headers.extend(access.headers);
        params.extend(access.params);
        headers.extend(cookie_rows(cookies, spare_cookies));
        if let Some(media) = accept.or_else(|| wanted_media(operation)) {
            headers.insert(0, Field::new("Accept", media));
        }
        if let Some(media) = body.media {
            headers.insert(0, Field::new("Content-Type", media));
        }

        // Xếp theo tag thì tên folder đã nói tag đầu tiên.
        let is_said = self.settings.folders == Folders::Tags && !operation.tags.is_empty();
        let tags = &operation.tags[usize::from(is_said)..];
        let request = RequestDoc {
            name: text::name(operation, self.settings.names),
            description: self.description(operation),
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            method: operation.method.clone(),
            url,
            params,
            path_params,
            headers,
            auth: access.auth,
            body: body.main,
            saved_bodies: body.saved,
            examples: if self.settings.examples {
                self.examples(operation, id)
            } else {
                vec![]
            },
            ..RequestDoc::default()
        };
        for issue in operation.issues.iter().chain(&self.schemas.take_issues()) {
            self.issue(id, issue);
        }
        request
    }

    fn description(&self, operation: &Operation) -> String {
        let is_shown = self.settings.names == super::Names::Summary;
        let summary = if is_shown { "" } else { operation.summary };
        let body = operation.body.as_ref().map_or("", |body| body.description);
        let docs = text::link(operation.docs);
        text::paragraphs(&[summary, operation.description, body, &docs])
    }

    /// Cả phần sau dấu `?` là một giá trị. Object thì tách được thành từng dòng.
    fn whole_query(&self, param: &Param<'a>) -> Vec<Field> {
        let value = self.param_value(param);
        let is_form = param.media.is_none_or(|media| media.contains("urlencoded"));
        if is_form && value.is_object() {
            let param = Param {
                explodes: true,
                media: None,
                ..param.clone()
            };
            return self.rows(&param, &value);
        }
        let name = if param.media.is_some_and(|media| is_json(&essence(media))) {
            value.to_string()
        } else {
            param::plain(&value)
        };
        vec![Field {
            name,
            description: self.describe(param),
            enabled: param.is_required || self.settings.optional,
            ..Field::default()
        }]
    }

    /// Chuẩn nói bỏ qua tham số `Accept`, nhưng giá trị ghi rõ ở đó là kiểu mà API muốn.
    fn written_accept(&self, param: &Param<'a>) -> Option<String> {
        let sampler = self.sampler(Side::Request);
        let own = param.examples.first().map(|_| self.param_value(param));
        let value = own.or_else(|| sampler.authored(param.schema?))?;
        Some(param::plain(&value)).filter(|value| value.contains('/'))
    }
}

/// Kiểu nội dung của response thành công đầu tiên.
fn wanted_media(operation: &Operation) -> Option<String> {
    let responses = &operation.responses;
    let good = responses.iter().find(|one| one.status.starts_with('2'));
    let good = good.or_else(|| responses.iter().find(|one| one.status == "default"))?;
    let json = good.contents.iter().find(|one| is_json(&one.kind()));
    let media = json.or(good.contents.first())?.media.trim();
    (media.contains('/') && !media.contains('*')).then(|| media.to_owned())
}

type Cookie = (String, String, String);

/// Cookie nào cũng đi trong cùng một header. Cookie đang tắt thì để riêng để còn bật được.
fn cookie_rows(on: Vec<Cookie>, off: Vec<Cookie>) -> Vec<Field> {
    let mut rows = vec![];
    if !on.is_empty() {
        let pairs: Vec<String> = on
            .iter()
            .map(|(name, value, _)| format!("{name}={value}"))
            .collect();
        let descriptions: Vec<&str> = on
            .iter()
            .map(|(_, _, description)| description.as_str())
            .filter(|description| !description.is_empty())
            .collect();
        rows.push(Field {
            description: descriptions.join(" "),
            ..Field::new("Cookie", pairs.join("; "))
        });
    }
    rows.extend(off.into_iter().map(|(name, value, description)| Field {
        description,
        enabled: false,
        ..Field::new("Cookie", format!("{name}={value}"))
    }));
    rows
}
