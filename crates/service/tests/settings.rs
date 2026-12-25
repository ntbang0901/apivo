mod support;

use serde_json::json;
use support::Bench;

#[tokio::test(flavor = "multi_thread")]
async fn every_way_of_sending_has_a_stated_default() {
    let bench = Bench::new().await;
    let settings = bench.call("settings.get", json!({})).await;
    assert_eq!(
        settings["send"],
        json!({
            "httpVersion": "1.1",
            "verifyTls": true,
            "followRedirects": true,
            "maxRedirects": 10,
            "keepMethod": false,
            "keepAuthorization": false,
            "sendReferer": true,
            "encodeUrl": true,
            "useCookies": true,
            "alwaysSendBody": false,
            "lenientParsing": false,
            "serverCipherOrder": false,
            "timeoutMs": 0,
            "disabledTls": [],
            "ciphers": [],
            "hiddenHeaders": [],
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blank_way_of_sending_goes_back_to_the_default() {
    let bench = Bench::new().await;
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["send"]["maxRedirects"] = json!(3);
    settings["send"]["verifyTls"] = json!(null);
    bench
        .call("settings.set", json!({ "settings": settings }))
        .await;
    let saved = bench.call("settings.get", json!({})).await;
    assert_eq!(saved["send"]["maxRedirects"], 3);
    assert_eq!(saved["send"]["verifyTls"], true);
}
