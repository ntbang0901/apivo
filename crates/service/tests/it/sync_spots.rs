//! Picking single places of an item both machines edited.

use s1post_server::testing::TestServer;
use serde_json::{Value, json};

use crate::{
    support::Bench,
    sync::{asked, by_hand, find, item, pair, set, sync},
};

fn headers(trace: &str, page: &str) -> Value {
    json!([{ "name": "X-Trace", "value": trace }, { "name": "X-Page", "value": page }])
}

/// The two machines clash on address and header: if one row was edited by both, the whole table
/// becomes a question, so a row only An edited must show for choosing too.
async fn two_spots(an: &Bench, binh: &Bench) -> String {
    for bench in [an, binh] {
        by_hand(bench).await;
    }
    let one = find(an, "Một").await;
    set(an, &one, json!({ "headers": headers("0", "0") })).await;
    sync(an).await;
    sync(binh).await;
    set(
        an,
        &one,
        json!({ "url": "https://an.test/1", "headers": headers("an", "an") }),
    )
    .await;
    set(
        binh,
        &one,
        json!({ "url": "https://binh.test/1", "headers": headers("binh", "0") }),
    )
    .await;
    sync(an).await;
    sync(binh).await;
    sync(an).await;
    one
}

fn spot<'a>(question: &'a Value, part: &str) -> &'a Value {
    let spots = question["spots"].as_array().unwrap();
    let found = spots.iter().find(|spot| spot["part"] == part);
    found.unwrap_or_else(|| panic!("{question}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn each_place_takes_its_own_side() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    let one = two_spots(&an, &binh).await;

    let question = asked(&an).await;
    let keys: Vec<&Value> = (question["spots"].as_array().unwrap().iter())
        .map(|spot| &spot["key"])
        .collect();
    assert_eq!(keys, ["/url", "/headers/=X-Trace", "/headers/=X-Page"]);
    let trace = spot(&question, "headers");
    assert_eq!(trace["row"], "X-Trace");
    let texts = [&trace["current"]["text"], &trace["other"]["text"]];
    assert!(texts.contains(&&json!("an")) && texts.contains(&&json!("binh")));

    // An's machine takes only the header from the other: other places are unchanged.
    let kept = item(&an, &one).await["doc"].clone();
    let taken = json!([trace["key"]]);
    let mixing = json!({ "question": question["id"], "other": taken, "reveal": false });
    let mixed = an.call("sync.mixed", mixing).await;
    assert_eq!(
        item(&an, &one).await["doc"],
        kept,
        "a preview writes nothing"
    );
    let answered = an
        .call(
            "sync.answer",
            json!({ "question": question["id"], "take": "picked", "other": taken }),
        )
        .await;
    let doc = item(&an, &one).await["doc"].clone();
    assert_eq!(doc["url"], kept["url"]);
    assert_eq!(doc["headers"][0]["value"], trace["other"]["text"]);
    assert_eq!(doc["headers"][1], kept["headers"][1]);
    for text in [&doc["url"], &doc["headers"][0]["value"]] {
        let text = text.as_str().unwrap();
        assert!(mixed["text"].as_str().unwrap().contains(text), "{mixed}");
    }

    // Answering on one machine settles it for all.
    sync(&an).await;
    sync(&binh).await;
    assert_eq!(item(&binh, &one).await["doc"]["headers"], doc["headers"]);
    assert_eq!(item(&binh, &one).await["doc"]["url"], doc["url"]);
    let left = binh
        .call("sync.questions", json!({ "reveal": false }))
        .await;
    assert_eq!(left, json!([]));

    an.call("sync.undoAnswer", json!({ "undo": answered["undo"] }))
        .await;
    assert_eq!(item(&an, &one).await["doc"]["headers"], kept["headers"]);
    assert_eq!(asked(&an).await["id"], question["id"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_place_that_no_longer_differs_is_refused() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let one = two_spots(&an, &binh.bench).await;
    let question = asked(&an).await;
    let other = spot(&question, "url")["other"]["text"].clone();
    // The user types exactly the other version while the chooser is open.
    set(&an, &one, json!({ "url": other })).await;
    let before = item(&an, &one).await["doc"].clone();
    let failed = an
        .fails(
            "sync.answer",
            json!({ "question": question["id"], "take": "picked", "other": ["/url"] }),
        )
        .await;
    assert!(failed.message.contains("changed"), "{}", failed.message);
    assert_eq!(item(&an, &one).await["doc"], before);
}

#[tokio::test(flavor = "multi_thread")]
async fn places_with_different_secrets_are_listed_but_covered() {
    let server = TestServer::start().await;
    let (an, binh, _) = pair(&server).await;
    let binh = binh.bench;
    for bench in [&an, &binh] {
        by_hand(bench).await;
    }
    let one = find(&an, "Một").await;
    let key = |value: &str| json!({ "headers": [{ "name": "Authorization", "value": value }] });
    set(&an, &one, key("Bearer 0")).await;
    sync(&an).await;
    sync(&binh).await;
    set(&an, &one, key("Bearer khoa-rieng-cua-an")).await;
    set(&binh, &one, key("Bearer khoa-rieng-cua-binh")).await;
    sync(&an).await;
    sync(&binh).await;
    sync(&an).await;

    let question = asked(&an).await;
    let row = spot(&question, "headers");
    assert_eq!(row["row"], "Authorization");
    assert!(!question.to_string().contains("khoa-rieng"), "{question}");
    let mixing = |reveal: bool| json!({ "question": question["id"], "other": [row["key"]], "reveal": reveal });
    let mixed = an.call("sync.mixed", mixing(false)).await;
    assert!(!mixed.to_string().contains("khoa-rieng"), "{mixed}");
    let mixed = an.call("sync.mixed", mixing(true)).await;
    assert!(mixed.to_string().contains("khoa-rieng"), "{mixed}");
}
