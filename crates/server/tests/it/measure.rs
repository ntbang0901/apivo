//! Measurements at scale on the real executable. No thresholds; run by hand with `-- --ignored
//! --nocapture`.

use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::json;

use crate::binary::{serve, set_up, sign_in};

fn memory(pid: u32) -> f64 {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse::<f64>().unwrap() / 1024.0
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measures, does not check"]
async fn ten_thousand_items_and_two_hundred_waiting_machines() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let password = format!("a long enough passphrase {}", std::process::id());
    let address = set_up(&data, &password);
    let serving = serve(&data, address, Stdio::null()).await;
    let pid = serving.0.id();
    let an = sign_in(&data, address, &password).await;
    let new = json!({ "name": "Shared", "id": "w-1" });
    assert_eq!(an.call("POST", "/workspaces", new).await.0, 200);
    tokio::time::sleep(Duration::from_secs(1)).await;
    println!("idle: {:.1} MB", memory(pid));

    let (_, chain) = an.get("/workspaces/w-1/chain").await;
    let epoch = chain[0]["id"].as_str().unwrap().to_owned();
    let started = Instant::now();
    for pack in 0..20 {
        let ops: Vec<_> = (0..500)
            .map(|n| {
                let id = format!("r{pack}-{n}");
                let content = json!({ "kind": "request", "name": format!("Request {id}"), "method": "GET",
                                      "url": "https://api.example.test/v1/orders?page=1" });
                let parent = if n == 0 { None } else { Some(format!("r{pack}-0")) };
                json!({ "id": id, "kind": "request", "content": content,
                        "place": { "parent": parent, "order": n } })
            })
            .collect();
        let body = json!({ "id": format!("p{pack}"), "epoch": epoch, "ops": ops });
        let (status, body) = an.call("POST", "/workspaces/w-1/push", body).await;
        assert_eq!(status, 200, "{body}");
    }
    println!("push 10,000: {} ms", started.elapsed().as_millis());

    let started = Instant::now();
    let path = format!("/workspaces/w-1/pull?epoch={epoch}");
    let (_, resync) = an.get(&path).await;
    let detail = &resync["error"]["detail"];
    let (view, began) = (
        detail["view"].as_str().unwrap(),
        detail["seq"].as_i64().unwrap(),
    );
    let (mut after, mut pulled) = (0, 0);
    loop {
        let page = format!("{path}&view={view}&after={after}&began={began}");
        let (status, body) = an.get(&page).await;
        assert_eq!(status, 200, "{body}");
        pulled += body["items"].as_array().unwrap().len();
        after = body["next"].as_i64().unwrap();
        if body["more"] == false {
            break;
        }
    }
    assert_eq!(pulled, 10_000);
    println!(
        "pull 10,000: {} ms, memory {:.1} MB",
        started.elapsed().as_millis(),
        memory(pid)
    );

    let tag = an.get("/changes").await.1["tag"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut waiting = vec![];
    for n in 0..200 {
        // Connect in waves to fit macOS's queue and one key's rate limit (burst of 100, 20 a
        // second).
        if n % 40 == 39 {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        let (who, path) = (an.clone(), format!("/changes?tag={tag}&wait=25"));
        waiting.push(tokio::spawn(async move { who.get(&path).await.0 }));
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    println!("200 machines waiting for news: {:.1} MB", memory(pid));
    for one in waiting {
        assert_eq!(one.await.unwrap(), 200);
    }
}
