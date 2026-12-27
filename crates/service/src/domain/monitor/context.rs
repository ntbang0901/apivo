//! Những gì đi theo một lượt chạy của monitor.

use std::sync::{Arc, Mutex};

use s1post_store::SendSettings;
use serde_json::Value;

use crate::{AppSettings, space::lock};

pub(crate) struct OfMonitor {
    pub id: String,
    /// Cài đặt của app, với cách gửi riêng của monitor đè lên.
    pub settings: Arc<AppSettings>,
    /// Không có người ngồi đó: không hỏi gì, không mở gì.
    pub alone: bool,
    refused: Mutex<Vec<String>>,
}

impl OfMonitor {
    pub fn new(id: &str, app: Arc<AppSettings>, own: &SendSettings, alone: bool) -> Self {
        Self {
            id: id.to_owned(),
            settings: with_send(app, own),
            alone,
            refused: Mutex::default(),
        }
    }

    /// Một việc phải có người mới làm được, nên lượt này không làm.
    pub fn refuse(&self, why: String) {
        let mut refused = lock(&self.refused);
        if !refused.contains(&why) {
            refused.push(why);
        }
    }

    pub fn refusals(&self) -> Vec<String> {
        lock(&self.refused).clone()
    }
}

fn with_send(app: Arc<AppSettings>, own: &SendSettings) -> Arc<AppSettings> {
    let is_set = |value: &Value| match value {
        Value::Null => false,
        Value::Array(list) => !list.is_empty(),
        _ => true,
    };
    let merged = serde_json::to_value(&app.send).and_then(|mut all| {
        if let (Value::Object(all), Value::Object(own)) = (&mut all, serde_json::to_value(own)?) {
            all.extend(own.into_iter().filter(|(_, value)| is_set(value)));
        }
        serde_json::from_value::<SendSettings>(all)
    });
    match merged {
        Ok(send) if send != app.send => Arc::new(AppSettings {
            send,
            ..(*app).clone()
        }),
        _ => app,
    }
}
