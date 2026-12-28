//! Thunder Client: exported files, the `thunder-tests/` folder in a repo, and the data folder in VS Code.

mod chain;
mod environment;
mod request;
mod system;
mod tests_table;
mod tree;

use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    foreign::{self, field_of, list_of},
    text::{decode, top_keys},
};

pub struct ThunderClient;

/// The collection list of the whole data folder; requests sit in the file beside it.
pub(crate) const COLLECTIONS: &str = "thunderCollection.json";
pub(crate) const REQUESTS: &str = "thunderclient.json";
pub(crate) const ENVIRONMENTS: &str = "thunderEnvironment.json";

impl Format for ThunderClient {
    fn id(&self) -> &'static str {
        "thunder-client"
    }

    fn name(&self) -> &'static str {
        "Thunder Client"
    }

    fn recognizes(&self, source: &Source) -> bool {
        if [COLLECTIONS, REQUESTS, ENVIRONMENTS].contains(&source.name) {
            return true;
        }
        let text = decode(source.bytes);
        let keys = top_keys(&text);
        let has = |key: &str| keys.contains(&key);
        (has("client") || has("clientName")) && source.head().contains("\"Thunder Client\"")
            || has("_id") && (has("colName") && has("folders") || has("data") && has("name"))
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let file = foreign::json(source.bytes)?;
        let mut bundle = Bundle::default();
        // Read by content, not by name: exported files are often renamed `thunderclient.json`.
        match &file {
            Value::Array(list) => {
                let mut requests = vec![];
                let mut collections = vec![];
                for one in list {
                    if one.get("url").is_some() {
                        requests.push(one.clone());
                    } else if one.get("colName").is_some() || one.get("folders").is_some() {
                        collections.push(one);
                    } else if is_environment(one) {
                        environment::read(one, &mut bundle);
                    }
                }
                if source.name == COLLECTIONS {
                    requests.extend(requests_beside(beside, &mut bundle));
                }
                tree::of_folder(&collections, &requests, beside, &mut bundle);
            }
            one if is_environment(one) => environment::read(one, &mut bundle),
            one => {
                let own: Vec<&Value> = list_of(one, "requests").iter().collect();
                tree::collection(one, &own, beside, &mut bundle);
            }
        }
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

/// Requests of the data folder are in the file beside the collection list.
fn requests_beside(beside: &dyn Beside, bundle: &mut Bundle) -> Vec<Value> {
    let Ok(bytes) = beside.read(REQUESTS) else {
        return vec![];
    };
    match foreign::json(&bytes) {
        Ok(Value::Array(list)) => list,
        Ok(one) => list_of(&one, "requests").to_vec(),
        Err(error) => {
            bundle.note(REQUESTS, format!("{error}, so there are no requests"));
            vec![]
        }
    }
}

fn is_environment(value: &Value) -> bool {
    value.get("environmentName").is_some()
        || value.get("data").is_some()
        || !field_of(value, "name").is_empty() && value.get("variables").is_some()
}

#[cfg(test)]
mod tests;
