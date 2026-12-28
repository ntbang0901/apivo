//! Each test file uses a different part.
#![allow(dead_code)]

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use s1post_http::{Client, ClientConfig};
use s1post_keystore::{Call, Config, Credentials, Environment, Keeper, Session, Sessions, Store};
use serde_json::{Value, json};

#[derive(Default)]
pub struct Memory {
    pub kept: Mutex<HashMap<String, Session>>,
    pub calls: Mutex<Vec<Call>>,
    /// What a user would be told: `false` when a wait starts, `true` when it is over.
    pub waits: Mutex<Vec<bool>>,
}

impl Memory {
    pub fn log(&self) -> String {
        format!("{:?}", self.calls.lock().unwrap())
    }

    pub fn whats(&self) -> Vec<String> {
        let calls = self.calls.lock().unwrap();
        calls.iter().map(|call| call.what.clone()).collect()
    }
}

impl Sessions for Memory {
    fn load(&self, store: &str) -> Option<Session> {
        self.kept.lock().unwrap().get(store).cloned()
    }

    fn save(&self, store: &str, session: Option<&Session>) {
        let mut kept = self.kept.lock().unwrap();
        match session {
            Some(session) => kept.insert(store.into(), session.clone()),
            None => kept.remove(store),
        };
    }

    fn reading(&self, _: &Store, done: bool) {
        self.waits.lock().unwrap().push(done);
    }

    fn called(&self, call: &Call) {
        self.calls.lock().unwrap().push(call.clone());
    }
}

pub fn keeper() -> Keeper {
    keeper_at(None, None, vec![])
}

pub fn keeper_at(home: Option<PathBuf>, aws: Option<PathBuf>, path: Vec<PathBuf>) -> Keeper {
    Keeper::new(Environment {
        client: Client::new(ClientConfig::default()).unwrap(),
        home,
        aws,
        search_path: Arc::new(move |_| path.clone()),
        processes: true,
    })
}

pub fn store(config: Value, credentials: Value) -> Store {
    let config: Config = serde_json::from_value(config).unwrap();
    let credentials: Credentials = serde_json::from_value(credentials).unwrap();
    Store {
        id: "store-1".into(),
        name: "Company store".into(),
        config,
        credentials,
        remember: true,
    }
}

pub fn vault(address: String, auth: Value) -> Value {
    json!({ "kind": "hashiCorp", "address": address, "namespace": "team-a", "auth": auth })
}
