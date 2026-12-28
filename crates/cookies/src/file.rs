//! The `tough-cookie` JSON format.

use std::collections::HashMap;
use std::collections::hash_map::Entry::{Occupied, Vacant};

use s1post_core::value_to_text;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description};

use crate::cookie::{Cookie, CookieError, Entry};
use crate::{date, domain, parse};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    key: Option<String>,
    #[serde(default)]
    value: Value,
    domain: Option<String>,
    path: Option<String>,
    expires: Option<String>,
    /// A number of seconds, or the text `Infinity` or `-Infinity`.
    max_age: Option<Value>,
    secure: Option<bool>,
    http_only: Option<bool>,
    host_only: Option<bool>,
    same_site: Option<String>,
    creation: Option<String>,
}

pub(crate) fn read(text: &str, now_ms: i64) -> Result<Vec<Entry>, CookieError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut doc: Value = serde_json::from_str(text).map_err(|e| {
        CookieError::File(format!(
            "invalid JSON at line {}, column {}",
            e.line(),
            e.column()
        ))
    })?;
    let Some(Value::Array(list)) = doc.get_mut("cookies").map(Value::take) else {
        return Err(CookieError::File("there is no \"cookies\" list".into()));
    };
    let mut entries: Vec<Entry> = Vec::with_capacity(list.len());
    let mut places = HashMap::with_capacity(list.len());
    for (at, item) in list.into_iter().enumerate() {
        let entry = entry(item, now_ms)
            .map_err(|why| CookieError::File(format!("cookie {}: {why}", at + 1)))?;
        match places.entry(entry.slot()) {
            Occupied(place) => entries[*place.get()] = entry,
            Vacant(place) => {
                place.insert(entries.len());
                entries.push(entry);
            }
        }
    }
    entries.sort_by_key(Entry::created_ms);
    Ok(entries)
}

fn entry(item: Value, now_ms: i64) -> Result<Entry, &'static str> {
    // A serde error includes the wrong value, which may be cookie content, so it is not passed on.
    let saved: Saved = serde_json::from_value(item).map_err(|_| "a field has the wrong type")?;
    let domain = saved.domain.unwrap_or_default().to_ascii_lowercase();
    let domain = domain.strip_prefix('.').unwrap_or(&domain);
    if domain.is_empty() {
        return Err("the domain is missing");
    }
    let (name, value) = (saved.key.unwrap_or_default(), value_to_text(&saved.value));
    if parse::has_control(&name) || parse::has_control(&value) {
        return Err("it has control characters");
    }
    let created_ms = match saved.creation.as_deref() {
        None | Some("Infinity") => now_ms,
        Some(text) => millis(text)?,
    };
    let expires_ms = match (saved.max_age, saved.expires.as_deref()) {
        (Some(age), _) if !age.is_null() => match age.as_str() {
            Some("Infinity") => None,
            Some("-Infinity") => Some(0),
            Some(_) => return Err("maxAge is not a number"),
            // Casting to i64 saturates when the number is too large.
            None => Some(date::after(
                created_ms,
                age.as_f64().ok_or("maxAge is not a number")? as i64,
            )),
        },
        (_, None | Some("Infinity")) => None,
        (_, Some(text)) => Some(millis(text)?),
    };
    Ok(Entry::new(
        Cookie {
            name,
            value,
            domain: domain.into(),
            // Files may carry `Domain=com`; sending it to subdomains would send it to every `.com` site.
            host_only: saved.host_only.unwrap_or(false) || domain::is_public_suffix(domain),
            path: match saved.path {
                Some(path) if path.starts_with('/') => path,
                _ => "/".into(),
            },
            expires: None,
            max_age: None,
            secure: saved.secure.unwrap_or(false),
            http_only: saved.http_only.unwrap_or(false),
            same_site: saved.same_site.as_deref().and_then(parse::same_site),
            created: 0,
        },
        created_ms,
        expires_ms,
    ))
}

pub(crate) fn write<'a>(entries: impl Iterator<Item = &'a Entry>) -> Value {
    let cookies: Vec<Value> = entries.map(saved).collect();
    // tough-cookie applies these options to the jar on import: `enableLooseMode` is needed for that jar to
    // keep accepting cookies without `=`.
    json!({
        "version": "tough-cookie@4.1.3",
        "storeType": "MemoryCookieStore",
        "rejectPublicSuffixes": true,
        "enableLooseMode": true,
        "allowSpecialUseDomain": true,
        "prefixSecurity": "silent",
        "cookies": cookies,
    })
}

/// tough-cookie omits any field that has its default value; so does this.
pub(crate) fn saved(entry: &Entry) -> Value {
    let cookie = entry.cookie();
    let mut out = Map::new();
    let mut put = |key: &str, value: Value| {
        out.insert(key.into(), value);
    };
    if !cookie.name.is_empty() {
        put("key", json!(cookie.name));
    }
    put("value", json!(cookie.value));
    if let Some(at) = entry.expires_ms() {
        put("expires", json!(iso(at)));
    }
    put("domain", json!(cookie.domain));
    put("path", json!(cookie.path));
    if cookie.secure {
        put("secure", json!(true));
    }
    if cookie.http_only {
        put("httpOnly", json!(true));
    }
    put("hostOnly", json!(cookie.host_only));
    put("creation", json!(iso(entry.created_ms())));
    put("lastAccessed", json!(iso(entry.created_ms())));
    if let Some(same_site) = &cookie.same_site {
        put("sameSite", json!(same_site));
    }
    Value::Object(out)
}

fn millis(text: &str) -> Result<i64, &'static str> {
    const UNREADABLE: &str = "it has a date that cannot be read";
    let at = OffsetDateTime::parse(text, &Rfc3339).map_err(|_| UNREADABLE)?;
    i64::try_from(at.unix_timestamp_nanos().div_euclid(1_000_000)).map_err(|_| UNREADABLE)
}

fn iso(ms: i64) -> String {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
        ))
        .unwrap_or_default()
}
