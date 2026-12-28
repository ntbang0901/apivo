//! Time reading a 50 MB HAR file. Run separately with `--ignored`, since the figure depends on the machine.

use std::time::Instant;

use s1post_exchange::{Alone, Chosen, Source, formats};
use serde_json::{Map, json};

fn entry(index: usize, body: &str) -> serde_json::Value {
    json!({
        "pageref": "page_1",
        "_resourceType": "xhr",
        "request": {
            "method": "GET",
            "url": format!("https://kho.test/api/items/{index}?page=1&q=c%C3%A0"),
            "headers": [
                { "name": "Accept", "value": "application/json" },
                { "name": "Authorization", "value": "Bearer phien-lam-viec-cua-lan" },
                { "name": "Cookie", "value": format!("sid=phien-{}", index) },
                { "name": "User-Agent", "value": "Mozilla/5.0" },
            ],
        },
        "response": {
            "status": 200,
            "statusText": "OK",
            "headers": [{ "name": "Content-Type", "value": "application/json" }],
            "content": { "mimeType": "application/json", "text": body },
        },
    })
}

#[test]
#[ignore = "timing measurement, run by hand"]
fn fifty_megabytes_of_traffic() {
    let row = r#"{"id":9007199254740993,"name":"Cà phê sữa đá","tags":["a","b"],"keyName":"x"},"#;
    let body = format!("{{\"items\":[{}{{}}]}}", row.repeat(300));
    let count = 50 * 1024 * 1024 / (body.len() * 5 / 4 + 500);
    let entries: Vec<_> = (0..count).map(|index| entry(index, &body)).collect();
    let text = json!({ "log": { "version": "1.2", "entries": entries } }).to_string();
    let source = Source {
        name: "to.har",
        bytes: text.as_bytes(),
    };
    let started = Instant::now();
    let format = formats()
        .iter()
        .find(|format| format.recognizes(&source))
        .unwrap();
    let empty = Map::new();
    let bundle = format
        .read(&source, &Chosen::new(format.options(), &empty), &Alone)
        .unwrap();
    eprintln!(
        "{} MB, {count} entries, read in {:?}",
        text.len() / 1024 / 1024,
        started.elapsed()
    );
    assert_eq!(bundle.collections[0].children.len(), count);
}
