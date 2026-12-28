//! Guesses fake data fitting a field's name and type. Only values the schema does not constrain are changed, so
//! the response still fits the schema.

use serde_json::{Value, json};

const PEOPLE: [&str; 10] = [
    "users",
    "customers",
    "accounts",
    "members",
    "contacts",
    "employees",
    "people",
    "authors",
    "profiles",
    "students",
];
const GOODS: [&str; 3] = ["products", "items", "goods"];

/// Field names without `_`, `-` and capitals, with the dynamic variable for each.
const NAMES: &[(&[&str], &str)] = &[
    (&["email", "emailaddress"], "$randomEmail"),
    (
        &["phone", "phonenumber", "mobile", "tel"],
        "$randomPhoneNumber",
    ),
    (&["firstname", "givenname"], "$randomFirstName"),
    (&["lastname", "surname", "familyname"], "$randomLastName"),
    (
        &["fullname", "displayname", "customername", "author", "owner"],
        "$randomFullName",
    ),
    (&["username", "login"], "$randomUserName"),
    (
        &[
            "createdat",
            "updatedat",
            "timestamp",
            "createddate",
            "updateddate",
        ],
        "$isoTimestamp",
    ),
    (&["avatar", "avatarurl"], "$randomAvatarImage"),
    (
        &["image", "imageurl", "photo", "photourl", "thumbnail"],
        "$randomImageUrl",
    ),
    (
        &["url", "website", "link", "href", "homepage"],
        "$randomUrl",
    ),
    (&["city"], "$randomCity"),
    (&["country"], "$randomCountry"),
    (
        &["address", "street", "streetaddress"],
        "$randomStreetAddress",
    ),
    (&["company", "companyname"], "$randomCompanyName"),
    (
        &[
            "description",
            "summary",
            "note",
            "notes",
            "bio",
            "content",
            "body",
            "message",
        ],
        "$randomLoremSentence",
    ),
    (&["title", "subject"], "$randomLoremWords"),
    (&["color", "colour"], "$randomColor"),
    (&["uuid", "guid"], "$guid"),
    (&["productname"], "$randomProductName"),
];

const NUMBERS: &[(&[&str], [f64; 5])] = &[
    (
        &["price", "unitprice", "cost", "amount", "total", "subtotal"],
        [19.9, 45.0, 129.5, 8.75, 250.0],
    ),
    (
        &["quantity", "qty", "count", "stock"],
        [1.0, 2.0, 3.0, 5.0, 8.0],
    ),
    (&["age"], [27.0, 34.0, 45.0, 19.0, 52.0]),
    (&["rating", "score"], [4.5, 3.8, 5.0, 4.1, 2.9]),
];

fn plain(field: &str) -> String {
    let kept = field.chars().filter(|one| !matches!(one, '_' | '-'));
    kept.flat_map(char::to_lowercase).collect()
}

/// The dynamic variable for a text field. `resource` is the record group, so a person's `name` differs from a product's.
fn by_name(field: &str, resource: &str) -> Option<String> {
    let field = plain(field);
    let resource = resource.to_lowercase();
    let variable = if field == "name" {
        if PEOPLE.contains(&resource.as_str()) {
            "$randomFullName"
        } else if GOODS.contains(&resource.as_str()) {
            "$randomProductName"
        } else {
            "$randomLoremWords"
        }
    } else {
        NAMES
            .iter()
            .find(|(names, _)| names.contains(&field.as_str()))?
            .1
    };
    Some(format!("{{{{{variable}}}}}"))
}

fn choices(schema: &Value) -> impl Iterator<Item = &Value> {
    let lists = ["allOf", "anyOf", "oneOf"].into_iter();
    lists
        .filter_map(|key| schema.get(key)?.as_array())
        .flatten()
}

pub(super) fn property<'a>(schema: &'a Value, name: &str) -> Option<&'a Value> {
    let own = schema.get("properties").and_then(|all| all.get(name));
    own.or_else(|| choices(schema).find_map(|one| property(one, name)))
}

pub(super) fn items(schema: &Value) -> Option<&Value> {
    schema
        .get("items")
        .or_else(|| choices(schema).find_map(items))
}

fn is_bound(schema: Option<&Value>, limits: &[&str]) -> bool {
    schema.is_some_and(|schema| {
        limits.iter().any(|key| schema.get(key).is_some())
            || choices(schema).any(|one| is_bound(Some(one), limits))
    })
}

fn text(
    value: &str,
    schema: Option<&Value>,
    field: &str,
    resource: &str,
    index: usize,
) -> Option<String> {
    if is_bound(
        schema,
        &["enum", "const", "pattern", "minLength", "maxLength"],
    ) {
        return None;
    }
    let format = schema
        .and_then(|one| one.get("format"))
        .and_then(Value::as_str);
    match format {
        Some("email") => Some("{{$randomEmail}}".into()),
        Some("uuid") => Some("{{$guid}}".into()),
        Some("date-time") => Some("{{$isoTimestamp}}".into()),
        Some("uri" | "url") => by_name(field, resource).or_else(|| Some("{{$randomUrl}}".into())),
        Some(_) => None,
        None => by_name(field, resource).or_else(|| {
            (value == "string" && !field.is_empty()).then(|| format!("{field} {}", index + 1))
        }),
    }
}

fn number(schema: Option<&Value>, field: &str, index: usize) -> Option<Value> {
    if is_bound(
        schema,
        &[
            "enum",
            "const",
            "multipleOf",
            "exclusiveMinimum",
            "exclusiveMaximum",
        ],
    ) {
        return None;
    }
    let field = plain(field);
    let (_, values) = NUMBERS
        .iter()
        .find(|(names, _)| names.contains(&field.as_str()))?;
    let mut value = values[index % values.len()];
    if schema.and_then(|one| one.get("type")) == Some(&json!("integer")) {
        value = value.round();
    }
    let limit = |key: &str| schema.and_then(|one| one.get(key)).and_then(Value::as_f64);
    if limit("minimum").is_some_and(|least| value < least)
        || limit("maximum").is_some_and(|most| value > most)
    {
        return None;
    }
    // `45` reads better than `45.0`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the numbers in the table are all small"
    )]
    Some(if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    })
}

/// Replaces the sample values in `value` with guessed data. `index` is the position of the record.
pub(super) fn fill(
    value: &mut Value,
    schema: Option<&Value>,
    field: &str,
    resource: &str,
    index: usize,
) {
    match value {
        Value::Object(fields) => {
            for (name, one) in fields {
                let schema = schema.and_then(|all| property(all, name));
                fill(one, schema, name, resource, index);
            }
        }
        Value::Array(list) => {
            for one in list {
                fill(one, schema.and_then(items), field, resource, index);
            }
        }
        Value::String(current) => {
            if let Some(better) = text(current, schema, field, resource, index) {
                *current = better;
            }
        }
        Value::Number(_) => {
            if let Some(better) = number(schema, field, index) {
                *value = better;
            }
        }
        Value::Null | Value::Bool(_) => {}
    }
}
