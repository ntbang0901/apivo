//! JSON: a top-level array, one object per line (NDJSON), or an array inside an object. Read as a stream,
//! except when the path to the array is a JSONPath that needs the whole document.

use std::{
    collections::HashMap,
    fmt,
    io::{BufRead, BufReader, Read},
    path::Path,
};

use jsonpath_rust::JsonPath;
use s1post_store::{JsonOptions, ReadOptions};
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::{Names, Summary, Watch, extension, failed, open};
use crate::{Cell, Column, Sink, Trouble};

/// Keep one column for the remaining keys.
const MOST_COLUMNS: usize = super::MOST_COLUMNS - 1;
const OVERFLOW: &str = "other_keys";
/// Separates nested keys, so that `{"a": {"b": 1}}` differs from `{"a.b": 1}`. Column names still show a dot.
const INTO: char = '\0';
const WHOLE_FILE: u64 = 200 * 1024 * 1024;

pub(super) fn read(
    path: &Path,
    options: &ReadOptions,
    sink: &mut dyn Sink,
    watch: &mut Watch<'_>,
) -> Result<Summary, Trouble> {
    let wanted = options
        .json
        .as_ref()
        .and_then(|json| json.rows.as_deref())
        .map(str::trim)
        .filter(|rows| !rows.is_empty());
    let mut rows = Rows {
        sink,
        watch,
        columns: HashMap::new(),
        names: Names::default(),
        total: std::fs::metadata(path)
            .map_err(|error| failed(path, error))?
            .len(),
        read: 0,
        count: 0,
        end: None,
    };
    let steps = wanted.map(simple_path);
    let used = match steps {
        Some(Some(steps)) => {
            if !stream(path, Some(&steps), &mut rows)? {
                return Err(no_array(path, wanted.unwrap_or_default(), &mut rows));
            }
            wanted.map(str::to_owned)
        }
        Some(None) => {
            query(path, wanted.unwrap_or_default(), &mut rows)?;
            wanted.map(str::to_owned)
        }
        None if is_lines(path)? => {
            lines(path, &mut rows)?;
            None
        }
        None => {
            if !stream(path, None, &mut rows)? {
                return Err(Trouble::file("no array of objects found in this JSON file"));
            }
            None
        }
    };
    Ok(Summary {
        used: ReadOptions {
            json: used.map(|rows| JsonOptions { rows: Some(rows) }),
            ..ReadOptions::default()
        },
        ..Summary::default()
    })
}

struct Rows<'a, 'w> {
    sink: &'a mut dyn Sink,
    watch: &'a mut Watch<'w>,
    columns: HashMap<String, usize>,
    names: Names,
    total: u64,
    read: u64,
    count: u64,
    /// Why reading stopped early: enough rows, or an error.
    end: Option<Result<(), Trouble>>,
}

impl Rows<'_, '_> {
    /// `false` once the receiver has enough.
    fn take(&mut self, row: Value) -> Result<bool, Trouble> {
        self.count += 1;
        if self.count.is_multiple_of(1000) {
            self.watch.check()?;
            (self.watch.progress)(self.read.min(self.total), self.total);
        }
        let mut cells = vec![];
        let mut overflow = Map::new();
        match row {
            Value::Object(map) => self.flatten("", map, &mut cells, &mut overflow)?,
            other => self.put("value".into(), other, &mut cells, &mut overflow)?,
        }
        if !overflow.is_empty() {
            let at = match self.columns.get(OVERFLOW) {
                Some(at) => *at,
                None => self.add(OVERFLOW, "json")?,
            };
            set(
                &mut cells,
                at,
                Cell::Text(Value::Object(overflow).to_string()),
            );
        }
        self.sink.row(cells)
    }

    fn flatten(
        &mut self,
        prefix: &str,
        map: Map<String, Value>,
        cells: &mut Vec<Cell>,
        overflow: &mut Map<String, Value>,
    ) -> Result<(), Trouble> {
        for (key, value) in map {
            let name = if prefix.is_empty() {
                key
            } else {
                format!("{prefix}{INTO}{key}")
            };
            match value {
                Value::Object(inner) if !inner.is_empty() => {
                    self.flatten(&name, inner, cells, overflow)?;
                }
                value => self.put(name, value, cells, overflow)?,
            }
        }
        Ok(())
    }

    fn put(
        &mut self,
        name: String,
        value: Value,
        cells: &mut Vec<Cell>,
        overflow: &mut Map<String, Value>,
    ) -> Result<(), Trouble> {
        let at = match self.columns.get(&name) {
            Some(at) => *at,
            None if self.columns.len() >= MOST_COLUMNS => {
                overflow.insert(name.replace(INTO, "."), value);
                return Ok(());
            }
            None => {
                let nested = matches!(value, Value::Array(_) | Value::Object(_));
                self.add(&name, if nested { "json" } else { "" })?
            }
        };
        let cell = match value {
            Value::Null => Cell::Null,
            Value::Bool(value) => Cell::Bool(value),
            Value::Number(number) => match number.as_i64() {
                Some(value) => Cell::Int(value),
                // Beyond i64 keep every digit; a float would round them away.
                None if number.is_u64() => Cell::Text(number.to_string()),
                None => number.as_f64().map_or(Cell::Null, Cell::Real),
            },
            Value::String(text) => Cell::Text(text),
            nested => Cell::Text(nested.to_string()),
        };
        set(cells, at, cell);
        Ok(())
    }

    fn add(&mut self, key: &str, kind: &str) -> Result<usize, Trouble> {
        let at = self.columns.len();
        let name = self.names.take(&key.replace(INTO, "."), at);
        self.columns.insert(key.to_owned(), at);
        self.sink.column(Column {
            name,
            kind: kind.into(),
        })?;
        Ok(at)
    }
}

fn set(cells: &mut Vec<Cell>, at: usize, cell: Cell) {
    if cells.len() <= at {
        cells.resize(at + 1, Cell::Null);
    }
    cells[at] = cell;
}

/// `$.a.b`, `$['a b']`: follow key names only. `None` for a more complex path.
fn simple_path(path: &str) -> Option<Vec<String>> {
    let mut rest = path.strip_prefix('$')?;
    let mut steps = vec![];
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            let end = after.find(['.', '[']).unwrap_or(after.len());
            let name = &after[..end];
            if name.is_empty() || name == "*" {
                return None;
            }
            steps.push(name.to_owned());
            rest = &after[end..];
        } else {
            let after = rest
                .strip_prefix("['")
                .or_else(|| rest.strip_prefix("[\""))?;
            let quote = if rest.starts_with("['") { "']" } else { "\"]" };
            let (name, after) = after.split_once(quote)?;
            steps.push(name.to_owned());
            rest = after;
        }
    }
    Some(steps)
}

/// Count bytes read to report progress.
struct Counted<R>(R, std::rc::Rc<std::cell::Cell<u64>>);

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.0.read(buffer)?;
        self.1.set(self.1.get() + count as u64);
        Ok(count)
    }
}

fn reader(path: &Path) -> Result<(impl Read, std::rc::Rc<std::cell::Cell<u64>>), Trouble> {
    let mut reader = BufReader::with_capacity(1 << 20, open(path)?);
    let buffer = reader.fill_buf().map_err(|error| failed(path, error))?;
    if buffer.starts_with(b"\xef\xbb\xbf") {
        reader.consume(3);
    }
    let read = std::rc::Rc::default();
    Ok((Counted(reader, std::rc::Rc::clone(&read)), read))
}

/// Walk to the array along `steps`, or the first array of objects, then emit each element.
fn stream(path: &Path, steps: Option<&[String]>, rows: &mut Rows<'_, '_>) -> Result<bool, Trouble> {
    let (source, read) = reader(path)?;
    let mut json = serde_json::Deserializer::from_reader(source);
    let mut found = false;
    let seek = Seek {
        steps,
        rows,
        found: &mut found,
        read: &read,
    };
    let result = seek.deserialize(&mut json);
    match rows.end.take() {
        Some(end) => end.map(|()| true),
        None => {
            result.and_then(|()| json.end()).map_err(broken)?;
            Ok(found)
        }
    }
}

struct Seek<'s, 'a, 'w> {
    steps: Option<&'s [String]>,
    rows: &'s mut Rows<'a, 'w>,
    found: &'s mut bool,
    read: &'s std::cell::Cell<u64>,
}

impl<'de> DeserializeSeed<'de> for Seek<'_, '_, '_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<(), D::Error> {
        source.deserialize_any(self)
    }
}

impl Seek<'_, '_, '_> {
    fn give<E: serde::de::Error>(&mut self, row: Value) -> Result<(), E> {
        self.rows.read = self.read.get();
        match self.rows.take(row) {
            Ok(true) => Ok(()),
            // serde can only stop midway through an error; the real reason is in `end`.
            Ok(false) => {
                self.rows.end = Some(Ok(()));
                Err(E::custom("enough"))
            }
            Err(trouble) => {
                self.rows.end = Some(Err(trouble));
                Err(E::custom("stop"))
            }
        }
    }
}

impl<'de> Visitor<'de> for Seek<'_, '_, '_> {
    type Value = ();

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a JSON value")
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut list: A) -> Result<(), A::Error> {
        let wanted = match self.steps {
            Some(steps) => steps.is_empty(),
            None => !*self.found,
        };
        if !wanted {
            while list.next_element::<IgnoredAny>()?.is_some() {}
            return Ok(());
        }
        let Some(first) = list.next_element::<Value>()? else {
            // An empty array named explicitly is a table with no rows.
            *self.found |= self.steps.is_some();
            return Ok(());
        };
        if self.steps.is_none() && !first.is_object() {
            while list.next_element::<IgnoredAny>()?.is_some() {}
            return Ok(());
        }
        *self.found = true;
        self.give(first)?;
        while let Some(row) = list.next_element::<Value>()? {
            self.give(row)?;
        }
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            let next = match self.steps {
                Some([first, rest @ ..]) if *first == key => Some(Some(rest)),
                None if !*self.found => Some(None),
                _ => None,
            };
            match next {
                Some(steps) => map.next_value_seed(Seek {
                    steps,
                    rows: &mut *self.rows,
                    found: &mut *self.found,
                    read: self.read,
                })?,
                None => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
}

/// The given path reaches no array: point at the arrays of objects that exist.
fn no_array(path: &Path, wanted: &str, rows: &mut Rows<'_, '_>) -> Trouble {
    let mut message = format!("no array found at {wanted}");
    if let Some(found) = whole(path)
        .ok()
        .and_then(|document| first_array(&document, "$"))
    {
        message = format!("{message}. Try: {found}");
    }
    rows.count = 0;
    Trouble::file(message)
}

fn first_array(value: &Value, at: &str) -> Option<String> {
    match value {
        Value::Array(items) => items
            .first()
            .filter(|item| item.is_object())
            .map(|_| at.into()),
        Value::Object(map) => map.iter().find_map(|(key, value)| {
            let plain = key.chars().all(|c| c.is_alphanumeric() || c == '_');
            let step = if plain {
                format!("{at}.{key}")
            } else {
                format!("{at}['{key}']")
            };
            first_array(value, &step)
        }),
        _ => None,
    }
}

fn whole(path: &Path) -> Result<Value, Trouble> {
    let size = std::fs::metadata(path)
        .map_err(|error| failed(path, error))?
        .len();
    if size > WHOLE_FILE {
        return Err(Trouble::file(
            "for files over 200 MB the path to the rows can only follow key names, such as $.data.items",
        ));
    }
    serde_json::from_reader(reader(path)?.0).map_err(broken)
}

fn query(path: &Path, wanted: &str, rows: &mut Rows<'_, '_>) -> Result<(), Trouble> {
    let document = whole(path)?;
    let found = document
        .query(wanted)
        .map_err(|_| Trouble::file(format!("{wanted} is not a valid JSONPath")))?;
    let items: Vec<&Value> = match found.as_slice() {
        [Value::Array(items)] => items.iter().collect(),
        _ => found,
    };
    if items.is_empty() {
        return Err(Trouble::file(format!("no array found at {wanted}")));
    }
    for item in items {
        if !rows.take(item.clone())? {
            break;
        }
    }
    Ok(())
}

/// A `.ndjson` extension, or a first line that is a whole object with another object line after it.
fn is_lines(path: &Path) -> Result<bool, Trouble> {
    if matches!(extension(path).as_str(), "ndjson" | "jsonl") {
        return Ok(true);
    }
    let mut head = String::new();
    let mut reader = BufReader::new(reader(path)?.0.take(1 << 20));
    let mut objects = 0;
    while objects < 2 {
        head.clear();
        match reader.read_line(&mut head) {
            Ok(0) => break,
            Ok(_) if head.trim().is_empty() => {}
            Ok(_) => {
                let line = head.trim();
                if objects == 0 {
                    if serde_json::from_str::<Map<String, Value>>(line).is_err() {
                        return Ok(false);
                    }
                } else if !line.starts_with('{') {
                    return Ok(false);
                }
                objects += 1;
            }
            // A long line cut in the middle of a character.
            Err(_) => return Ok(false),
        }
    }
    Ok(objects == 2)
}

fn lines(path: &Path, rows: &mut Rows<'_, '_>) -> Result<(), Trouble> {
    let (source, read) = reader(path)?;
    for (number, line) in BufReader::new(source).lines().enumerate() {
        let line = line.map_err(|error| failed(path, error))?;
        if line.trim().is_empty() {
            continue;
        }
        let row = serde_json::from_str(&line)
            .map_err(|_| Trouble::file(format!("line {} is not valid JSON", number + 1)))?;
        rows.read = read.get();
        if !rows.take(row)? {
            break;
        }
    }
    Ok(())
}

fn broken(error: serde_json::Error) -> Trouble {
    Trouble::file(format!(
        "the JSON file is invalid at line {}, column {}",
        error.line(),
        error.column()
    ))
}
