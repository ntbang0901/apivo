//! Một method của WADL thành một request.

mod body;

use s1post_exchange::{path, xml::Element};
use s1post_store::{Field, RequestDoc, VariableDoc};

use super::build::{Builder, Path, documentation};
use crate::xsd::owned;
use body::{body, responses};

pub struct Call<'c, 'a> {
    pub method: &'a Element,
    pub path: &'c Path<'a>,
}

pub fn request<'a>(builder: &Builder<'_, 'a>, call: &Call<'_, 'a>, owner: &str) -> RequestDoc {
    let method = call.method;
    let verb = match method.value("name").trim() {
        "" => "GET".to_owned(),
        verb => verb.to_uppercase(),
    };
    let title = method
        .children_named("doc")
        .filter_map(|doc| doc.attribute("title"))
        .next();
    let path = match call.path.path.as_str() {
        "" => "/",
        path => path,
    };
    let name = match (title, method.attribute("id")) {
        (Some(title), _) => title.to_owned(),
        (None, Some(id)) => id.to_owned(),
        (None, None) => format!("{verb} {path}"),
    };
    let mut doc = RequestDoc {
        name,
        description: documentation(method),
        method: verb,
        url: call.path.url.clone(),
        params: call.path.endpoint_params.clone(),
        auth: call.path.login.clone(),
        ..RequestDoc::default()
    };
    let asked = method.child("request");
    let params = call.path.params.iter().copied();
    let own = asked
        .into_iter()
        .flat_map(|asked| asked.children_named("param"));
    let mut matrix = vec![];
    for param in params.chain(own) {
        add_param(
            builder,
            &mut doc,
            &mut matrix,
            builder.declared.follow(param),
        );
    }
    path::place_params(&mut doc, |one| {
        let mut variables = builder.variables.borrow_mut();
        if variables.iter().all(|known| known.name != one.name) {
            variables.push(VariableDoc::new(
                &one.name,
                one.value.as_deref().unwrap_or_default(),
            ));
        }
        format!("{{{{{}}}}}", one.name)
    });
    for param in matrix {
        path::add_matrix(
            &mut doc.url,
            &param.name,
            param.value.as_deref().unwrap_or(""),
        );
    }
    if let Some(asked) = asked
        && let Some(first) = asked.children_named("representation").next()
    {
        body(builder, &mut doc, builder.declared.follow(first));
    }
    responses(builder, &mut doc, method, owner);
    doc
}

fn add_param(builder: &Builder, doc: &mut RequestDoc, matrix: &mut Vec<Field>, param: &Element) {
    let name = param.value("name");
    if name.is_empty() {
        return;
    }
    let is_required = param.value("required") == "true";
    let written = ["fixed", "default"]
        .iter()
        .find_map(|key| param.attribute(key));
    let options: Vec<&str> = param
        .children_named("option")
        .map(|option| option.value("value"))
        .collect();
    let value = written
        .or_else(|| options.first().copied())
        .map_or_else(|| sample_of(builder, param), str::to_owned);
    let mut description = documentation(param);
    if options.len() > 1 {
        description = format!("{description} Một trong: {}", options.join(", "));
    }
    let field = Field {
        description: description.trim().to_owned(),
        enabled: is_required || written.is_some() || builder.settings.optional,
        ..Field::new(name, value)
    };
    match param.value("style") {
        "template" => {
            doc.path_params.retain(|one| one.name != name);
            doc.path_params.push(Field {
                enabled: true,
                ..field
            });
        }
        "header" => doc.headers.push(field),
        "matrix" => matrix.extend(field.enabled.then_some(field)),
        _ => {
            doc.params.retain(|one| one.name != name);
            doc.params.push(field);
        }
    }
}

fn sample_of(builder: &Builder, param: &Element) -> String {
    let kind = param.value("type");
    if kind.is_empty() {
        return "string".into();
    }
    let (space, name) = owned(param.resolve(kind));
    builder.schemas.named_value(&space, &name)
}
