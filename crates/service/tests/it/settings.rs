use serde_json::json;

use crate::support::Bench;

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
            "urlRules": "new",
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

#[tokio::test(flavor = "multi_thread")]
async fn settings_travel_in_a_file_without_any_password() {
    let bench = Bench::new().await;
    let secret = json!({ "name": "proxy", "value": "mat-khau-proxy" });
    bench.call("settings.setSecret", secret).await;
    let mut settings = bench.call("settings.get", json!({})).await;
    settings["zoom"] = json!(130);
    settings["proxy"]["host"] = json!("an:mat-khau-trong-o@proxy.test");
    settings["shortcuts"] = json!({ "tab.close": "" });
    let set = json!({ "settings": settings });
    bench.call("settings.set", set).await;
    let path = bench.data_dir().join("cài đặt.json");
    bench.call("settings.export", json!({ "path": path })).await;
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("proxy.test"));
    assert!(!text.contains("mat-khau"), "{text}");

    let defaults = bench.call("settings.defaults", json!({})).await;
    assert_eq!(defaults["zoom"], 100);
    let set = json!({ "settings": defaults });
    bench.call("settings.set", set).await;
    let read = bench.call("settings.read", json!({ "path": path })).await;
    assert_eq!(read["settings"]["zoom"], 130);
    assert_eq!(read["settings"]["shortcuts"]["tab.close"], "");
    assert_eq!(read["skipped"], json!([]));
    let kept = bench.call("settings.get", json!({})).await;
    assert_eq!(kept["zoom"], 100, "reading a file is not yet applying it");
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_one_thing_leaves_what_another_window_changed() {
    let bench = Bench::new().await;
    let zoom = json!({ "change": { "zoom": 130 } });
    let theme = json!({ "change": { "theme": "dark" } });
    let shortcuts = json!({ "change": { "shortcuts": { "tab.close": "" } } });
    tokio::join!(
        bench.call("settings.change", zoom),
        bench.call("settings.change", theme),
        bench.call("settings.change", shortcuts),
    );
    let saved = bench.call("settings.get", json!({})).await;
    assert_eq!(saved["zoom"], 130);
    assert_eq!(saved["theme"], "dark");
    assert_eq!(saved["shortcuts"], json!({ "tab.close": "" }));
    let wrong = json!({ "change": { "theme": "tím", "zoom": 70 } });
    bench.fails("settings.change", wrong).await;
    let kept = bench.call("settings.get", json!({})).await;
    assert_eq!(kept["zoom"], 130);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_app_speaks_english() {
    let bench = Bench::new().await;
    let settings = bench.call("settings.get", json!({})).await;
    assert_eq!(settings["language"], "en");
}

#[tokio::test(flavor = "multi_thread")]
async fn sizes_that_would_make_the_app_unusable_are_pulled_back() {
    let bench = Bench::new().await;
    let path = bench.data_dir().join("sua-tay.json");
    let text = r#"{ "s1post": "settings", "version": 1, "settings": {
        "zoom": 0, "editor": { "fontSize": 9000, "indent": 0 } } }"#;
    std::fs::write(&path, text).unwrap();
    let read = bench.call("settings.read", json!({ "path": path })).await;
    assert_eq!(read["settings"]["zoom"], 60);
    assert_eq!(read["settings"]["editor"]["fontSize"], 40);
    assert_eq!(read["settings"]["editor"]["indent"], 1);

    let mut settings = bench.call("settings.get", json!({})).await;
    settings["zoom"] = json!(60000);
    let set = json!({ "settings": settings });
    bench.call("settings.set", set).await;
    let saved = bench.call("settings.get", json!({})).await;
    assert_eq!(saved["zoom"], 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settings_file_from_elsewhere_gives_what_it_can() {
    let bench = Bench::new().await;
    let path = bench.data_dir().join("khac.json");
    let write = |text: &str| std::fs::write(&path, text).unwrap();
    write(
        r#"{ "s1post": "settings", "version": 9, "settings": {
            "zoom": 90, "theme": "hồng", "laLam": 1, "editor": { "fontSize": 15 } } }"#,
    );
    let read = bench.call("settings.read", json!({ "path": path })).await;
    assert_eq!(read["settings"]["zoom"], 90);
    assert_eq!(read["settings"]["theme"], "system");
    assert_eq!(read["settings"]["editor"]["fontSize"], 15);
    assert_eq!(read["settings"]["editor"]["indent"], 4);
    assert_eq!(read["skipped"], json!(["theme", "laLam"]));

    for text in ["", "không phải json", "[]", r#"{ "info": {} }"#] {
        write(text);
        bench.fails("settings.read", json!({ "path": path })).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_light_or_dark_from_before_themes_keeps_its_side() {
    let bench = Bench::new().await;
    let path = bench.data_dir().join("cu.json");
    let text = r#"{ "s1post": "settings", "version": 1, "settings": { "theme": "dark" } }"#;
    std::fs::write(&path, text).unwrap();
    let read = bench.call("settings.read", json!({ "path": path })).await;
    assert_eq!(read["settings"]["theme"], "dark");
    assert_eq!(read["settings"]["fixedTheme"], "");
    assert_eq!(read["settings"]["dayTheme"], "ember-light");
    assert_eq!(read["settings"]["nightTheme"], "ember-dark");
}

/// Releases up to 0.2 wrote these ids into settings.
const RENAMED_THEMES: [(&str, &str); 9] = [
    ("cam-sang", "ember-light"),
    ("cam-toi", "ember-dark"),
    ("ro-net-sang", "high-contrast-light"),
    ("ro-net-toi", "high-contrast-dark"),
    ("solarized-sang", "solarized-light"),
    ("solarized-toi", "solarized-dark"),
    ("suong-som", "morning-mist"),
    ("vai-cham", "indigo-cloth"),
    ("neon-than", "neon-charcoal"),
];

#[tokio::test(flavor = "multi_thread")]
async fn a_theme_saved_under_its_old_id_opens_as_the_same_theme() {
    let mut bench = Bench::new().await;
    for (old, new) in RENAMED_THEMES {
        let change = json!({ "change": { "fixedTheme": old, "dayTheme": old, "nightTheme": old } });
        bench.call("settings.change", change).await;
        bench = bench.restart().await;
        let kept = bench.call("settings.get", json!({})).await;
        for field in ["fixedTheme", "dayTheme", "nightTheme"] {
            assert_eq!(kept[field], new, "{old} in {field}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settings_file_with_old_theme_ids_is_read_as_the_new_ones() {
    let bench = Bench::new().await;
    let path = bench.data_dir().join("old.json");
    let text = r#"{ "s1post": "settings", "version": 1, "settings": { "dayTheme": "suong-som", "nightTheme": "vai-cham" } }"#;
    std::fs::write(&path, text).unwrap();
    let read = bench.call("settings.read", json!({ "path": path })).await;
    assert_eq!(read["settings"]["dayTheme"], "morning-mist");
    assert_eq!(read["settings"]["nightTheme"], "indigo-cloth");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_theme_this_build_does_not_know_is_kept() {
    let bench = Bench::new().await;
    let newer = json!({ "change": { "theme": "dark", "fixedTheme": "cua-ban-sau" } });
    bench.call("settings.change", newer).await;
    let zoom = json!({ "change": { "zoom": 130 } });
    bench.call("settings.change", zoom).await;
    let kept = bench.call("settings.get", json!({})).await;
    assert_eq!(kept["theme"], "dark");
    assert_eq!(kept["fixedTheme"], "cua-ban-sau");
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_one_field_of_a_group_leaves_its_other_fields() {
    let bench = Bench::new().await;
    for change in [
        json!({ "history": { "enabled": false } }),
        json!({ "history": { "keep": 7 } }),
        json!({ "send": { "maxRedirects": 3 } }),
        json!({ "send": { "verifyTls": false } }),
        json!({ "shortcuts": { "tab.close": "Mod+1" } }),
        json!({ "shortcuts": { "tab.new": "Mod+2" } }),
        json!({ "proxy": { "bypass": ["a.test", "b.test"] } }),
        json!({ "proxy": { "bypass": ["c.test"] } }),
    ] {
        bench
            .call("settings.change", json!({ "change": change }))
            .await;
    }
    let saved = bench.call("settings.get", json!({})).await;
    assert_eq!(saved["history"]["enabled"], false);
    assert_eq!(saved["history"]["keep"], 7);
    assert_eq!(saved["send"]["maxRedirects"], 3);
    assert_eq!(saved["send"]["verifyTls"], false);
    // A list is replaced as a whole.
    assert_eq!(saved["shortcuts"], json!({ "tab.new": "Mod+2" }));
    assert_eq!(saved["proxy"]["bypass"], json!(["c.test"]));

    let cleared = json!({ "change": { "send": { "maxRedirects": null } } });
    bench.call("settings.change", cleared).await;
    let saved = bench.call("settings.get", json!({})).await;
    assert_eq!(
        saved["send"]["maxRedirects"], 10,
        "clearing a field restores the default"
    );
    assert_eq!(saved["send"]["verifyTls"], false);
}
