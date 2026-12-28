//! Running many scripts in a row must not swell the process. In its own file because it measures the whole process.
#![cfg(unix)]

mod support;

use std::process::Command;

use support::{error_of, run};

/// Memory this process occupies, in MB.
fn resident() -> usize {
    let id = std::process::id().to_string();
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &id])
        .output()
        .unwrap();
    let size = String::from_utf8(output.stdout).unwrap();
    size.trim().parse::<usize>().unwrap() / 1024
}

#[tokio::test]
async fn memory_of_finished_scripts_is_given_back() {
    let heavy = "const rows = [];
         for (let id = 0; id < 40000; id++) rows.push({ id, name: 'người dùng ' + id, tags: ['a', id] });
         let text = JSON.stringify(rows);
         for (let i = 0; i < 4; i++) { JSON.parse(text); text += ' '.repeat(100000); }
         const numbers = [];
         for (let i = 0; i < 300000; i++) numbers.push(i);";
    for _ in 0..3 {
        assert_eq!(error_of(&run(heavy).await.0), "");
    }
    let before = resident();
    for _ in 0..20 {
        run(heavy).await;
    }
    let growth = resident().saturating_sub(before);
    assert!(growth < 40, "grew by another {growth} MB after 20 runs");
}
