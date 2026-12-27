//! `pm.state`: dữ liệu mà code của mock giữ giữa các lời gọi, riêng theo từng phiên.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde_json::{Map, Value, json};

/// Một phiên giữ tối đa chừng này byte.
pub const MAX_SESSION: usize = 16 << 20;
/// Quá số này thì bỏ phiên lâu không dùng nhất.
const KEPT_SESSIONS: usize = 200;

/// Toàn bộ state, theo phiên rồi theo khóa. Phiên rỗng là phiên chung khi mock không tách phiên.
pub type Sessions = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Debug, Default)]
struct Session {
    values: BTreeMap<String, Value>,
    bytes: usize,
    used: u64,
}

#[derive(Debug, Default)]
struct Inner {
    sessions: HashMap<String, Session>,
    clock: u64,
    /// Tăng mỗi lần dữ liệu đổi, để nơi lưu biết có gì mới.
    version: u64,
}

/// State của một mock đang chạy, chung cho mọi kịch bản.
#[derive(Debug, Default)]
pub struct State(Mutex<Inner>);

fn size(key: &str, value: &Value) -> usize {
    key.len() + value.to_string().len()
}

fn sum(current: Option<&Value>, delta: &Value) -> Option<Value> {
    let current = match current {
        None => &json!(0),
        Some(value) => value,
    };
    let (Value::Number(a), Value::Number(b)) = (current, delta) else {
        return None;
    };
    match (a.as_i64(), b.as_i64()) {
        (Some(a), Some(b)) if a.checked_add(b).is_some() => Some(json!(a + b)),
        _ => Some(json!(a.as_f64()? + b.as_f64()?)),
    }
}

impl State {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Một lệnh của `pm.state`. `None` là `undefined`.
    pub fn apply(
        &self,
        session: &str,
        method: &str,
        key: Option<&str>,
        value: Option<Value>,
    ) -> Result<Option<Value>, String> {
        let mut inner = self.lock();
        let inner = &mut *inner;
        // Phiên chỉ đọc cũng là phiên đang dùng.
        inner.clock += 1;
        if let Some(one) = inner.sessions.get_mut(session) {
            one.used = inner.clock;
        }
        let key = key.unwrap_or_default();
        let found = |inner: &Inner| {
            let session = inner.sessions.get(session);
            session.and_then(|one| one.values.get(key).cloned())
        };
        match method {
            "get" => Ok(found(inner)),
            "has" => Ok(Some(json!(found(inner).is_some()))),
            "keys" | "size" | "toObject" => {
                let values = inner.sessions.get(session).map(|one| &one.values);
                let values = values.into_iter().flatten();
                Ok(Some(match method {
                    "keys" => json!(values.map(|(key, _)| key).collect::<Vec<_>>()),
                    "size" => json!(values.count()),
                    _ => Value::Object(
                        values
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect::<Map<_, _>>(),
                    ),
                }))
            }
            "delete" => {
                let removed = inner.remove(session, key);
                Ok(Some(json!(removed)))
            }
            "clear" => {
                if inner.sessions.remove(session).is_some() {
                    inner.version += 1;
                }
                Ok(None)
            }
            _ => {
                let given = value.unwrap_or_default();
                let current = found(inner);
                let (next, answer) = match method {
                    "set" => (given, None),
                    "increment" => {
                        if !given.is_number() {
                            return Err(format!(
                                "pm.state.increment(\"{key}\"): số cộng thêm phải là một số"
                            ));
                        }
                        let next = sum(current.as_ref(), &given).ok_or_else(|| {
                            format!("pm.state.increment(\"{key}\"): giá trị đang có không phải số")
                        })?;
                        (next.clone(), Some(next))
                    }
                    "push" | "addToSet" => {
                        let mut list = match current {
                            None => vec![],
                            Some(Value::Array(list)) => list,
                            Some(_) => {
                                return Err(format!(
                                    "pm.state.{method}(\"{key}\"): giá trị đang có không phải mảng"
                                ));
                            }
                        };
                        let adds = method == "push" || !list.contains(&given);
                        if adds {
                            list.push(given);
                        }
                        let answer = if method == "push" {
                            json!(list.len())
                        } else {
                            json!(adds)
                        };
                        (Value::Array(list), Some(answer))
                    }
                    other => return Err(format!("pm.state không có {other}")),
                };
                inner.put(session, key, next)?;
                Ok(answer)
            }
        }
    }

    pub fn version(&self) -> u64 {
        self.lock().version
    }

    pub fn snapshot(&self) -> Sessions {
        let inner = self.lock();
        let sessions = inner.sessions.iter();
        sessions
            .map(|(name, session)| (name.clone(), session.values.clone()))
            .collect()
    }

    /// Xóa mọi phiên.
    pub fn clear(&self) {
        let mut inner = self.lock();
        inner.sessions.clear();
        inner.version += 1;
    }

    /// Nạp lại state đã lưu từ lần chạy trước.
    pub fn load(&self, sessions: Sessions) {
        let mut inner = self.lock();
        for (session, values) in sessions {
            inner.clock += 1;
            for (key, value) in values {
                // Giá trị quá cỡ chỉ có khi file lưu bị sửa tay.
                let _ = inner.put(&session, &key, value);
            }
        }
    }
}

impl Inner {
    fn put(&mut self, session: &str, key: &str, value: Value) -> Result<(), String> {
        let added = size(key, &value);
        let known = self.sessions.get(session);
        let old = known
            .and_then(|one| one.values.get(key))
            .map_or(0, |old| size(key, old));
        let total = known.map_or(0, |one| one.bytes) - old + added;
        if total > MAX_SESSION {
            let limit = MAX_SESSION >> 20;
            return Err(format!(
                "pm.state quá {limit} MB nên không lưu được \"{key}\""
            ));
        }
        self.version += 1;
        if !self.sessions.contains_key(session) && self.sessions.len() >= KEPT_SESSIONS {
            let oldest = self.sessions.iter().min_by_key(|(_, one)| one.used);
            if let Some(oldest) = oldest.map(|(name, _)| name.clone()) {
                self.sessions.remove(&oldest);
            }
        }
        let entry = self.sessions.entry(session.to_owned()).or_default();
        entry.values.insert(key.to_owned(), value);
        entry.bytes = total;
        entry.used = self.clock;
        Ok(())
    }

    fn remove(&mut self, session: &str, key: &str) -> bool {
        let Some(entry) = self.sessions.get_mut(session) else {
            return false;
        };
        let Some(old) = entry.values.remove(key) else {
            return false;
        };
        entry.bytes -= size(key, &old);
        if entry.values.is_empty() {
            self.sessions.remove(session);
        }
        self.version += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{KEPT_SESSIONS, State};

    fn run(state: &State, method: &str, value: Value) -> Result<Option<Value>, String> {
        state.apply("", method, Some("k"), Some(value))
    }

    #[test]
    fn lists_and_counters_check_what_is_already_there() {
        let state = State::default();
        assert_eq!(run(&state, "get", json!(null)), Ok(None));
        assert_eq!(run(&state, "increment", json!(2)), Ok(Some(json!(2))));
        assert_eq!(run(&state, "increment", json!(3)), Ok(Some(json!(5))));
        let failed = run(&state, "push", json!(1)).unwrap_err();
        assert!(
            failed.contains("\"k\"") && failed.contains("mảng"),
            "{failed}"
        );
        assert_eq!(run(&state, "delete", json!(null)), Ok(Some(json!(true))));
        assert_eq!(run(&state, "addToSet", json!("a")), Ok(Some(json!(true))));
        assert_eq!(run(&state, "addToSet", json!("a")), Ok(Some(json!(false))));
        assert_eq!(run(&state, "push", json!("a")), Ok(Some(json!(2))));
        assert!(run(&state, "increment", json!(1)).is_err());
    }

    #[test]
    fn only_the_most_recent_sessions_are_kept() {
        let state = State::default();
        for at in 0..=KEPT_SESSIONS {
            state
                .apply(&at.to_string(), "set", Some("k"), Some(json!(at)))
                .unwrap();
        }
        let kept = state.snapshot();
        assert_eq!(kept.len(), KEPT_SESSIONS);
        assert!(!kept.contains_key("0") && kept.contains_key("1"));
        // Phiên chỉ đọc vẫn là phiên đang dùng.
        state.apply("1", "get", Some("k"), None).unwrap();
        run_in(&state, "mới");
        let kept = state.snapshot();
        assert!(kept.contains_key("1") && !kept.contains_key("2"));
    }

    fn run_in(state: &State, session: &str) {
        let written = state.apply(session, "set", Some("k"), Some(json!(1)));
        written.unwrap();
    }

    #[test]
    fn a_session_has_a_size_limit() {
        let state = State::default();
        let big = json!("x".repeat(9 << 20));
        assert!(run(&state, "set", big.clone()).is_ok());
        assert!(
            run(&state, "set", big.clone()).is_ok(),
            "ghi đè không cộng dồn"
        );
        let failed = state.apply("", "set", Some("khác"), Some(big)).unwrap_err();
        assert!(failed.contains("16 MB"), "{failed}");
    }
}
