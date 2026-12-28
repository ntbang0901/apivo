//! Check a value against keywords that need no look inside it.

use serde_json::Value as Json;

use super::{
    Type,
    check::{Checked, broken},
};
use crate::read::{Node, Value};

/// Allowed values of each element, declared on the array by mistake.
pub(super) fn is_about_items(types: &[Type], values: &Node) -> bool {
    let is_list = |one: &Node| matches!(one.value, Value::List(_) | Value::Null);
    types.contains(&Type::Array) && !values.list().iter().any(is_list)
}

pub(super) fn is_type(value: &Json, kind: Type) -> bool {
    match kind {
        Type::Null => value.is_null(),
        Type::Boolean => value.is_boolean(),
        Type::Integer => {
            value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|one| one.fract() == 0.0)
        }
        Type::Number => value.is_number(),
        Type::String => value.is_string(),
        Type::Array => value.is_array(),
        Type::Object => value.is_object(),
    }
}

pub(super) fn is_same(value: &Json, node: &Node, is_loose: bool) -> bool {
    match (value, &node.value) {
        (Json::Number(a), Value::Number(b)) => {
            a.to_string() == **b || a.as_f64() == b.parse::<f64>().ok()
        }
        (Json::String(text), Value::Number(_) | Value::Bool(_)) if is_loose => {
            node.plain() == Some(text)
        }
        (Json::Array(items), Value::List(nodes)) => {
            items.len() == nodes.len()
                && items
                    .iter()
                    .zip(nodes)
                    .all(|(item, node)| is_same(item, node, false))
        }
        (Json::Object(map), Value::Map(entries)) => {
            map.len() == entries.len()
                && map.iter().all(|(key, value)| {
                    node.get(key)
                        .is_some_and(|node| is_same(value, node, false))
                })
        }
        (Json::Number(_) | Json::Array(_) | Json::Object(_), _) => false,
        (value, _) => *value == node.to_json(),
    }
}

/// Compare big integers without floats, which are only exact up to 2^53.
fn compare(value: &Json, limit: &Node) -> Option<std::cmp::Ordering> {
    let limit = limit.plain()?;
    let whole = |value: &Json| {
        let signed = value.as_i64().map(i128::from);
        signed.or_else(|| value.as_u64().map(i128::from))
    };
    match (whole(value), limit.parse::<i128>()) {
        (Some(value), Ok(limit)) => Some(value.cmp(&limit)),
        _ => value.as_f64()?.partial_cmp(&limit.parse().ok()?),
    }
}

pub(super) fn number(value: &Json, node: &Node) -> Checked {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let against = |key: &str| node.get(key).and_then(|limit| compare(value, limit));
    let rules = [
        ("minimum", "exclusiveMinimum", Less),
        ("maximum", "exclusiveMaximum", Greater),
    ];
    for (closed, open, wrong) in rules {
        let order = against(closed);
        // OpenAPI 3.0 writes `exclusiveMinimum: true` next to `minimum`; from 3.1 it is the number itself.
        if order == Some(wrong) || (order == Some(Equal) && node.is_on(open)) {
            return broken(closed);
        }
        if against(open).is_some_and(|order| order == wrong || order == Equal) {
            return broken(open);
        }
    }
    if let (Some(step), Some(value)) = (node.number("multipleOf"), value.as_f64())
        && step > 0.0
    {
        let times = value / step;
        if (times - times.round()).abs() > 1e-9 * times.abs().max(1.0) {
            return broken("multipleOf");
        }
    }
    Ok(())
}
