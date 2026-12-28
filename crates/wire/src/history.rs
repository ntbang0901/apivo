use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One server start, and the sequence number at that moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Epoch {
    pub id: String,
    pub seq: i64,
}

/// An old version of an item, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub seq: i64,
    /// Milliseconds since 1970.
    pub at: i64,
    /// Empty when the viewer may not know it.
    pub by: String,
    pub deleted: bool,
    /// False when this version only moved the item.
    pub content_changed: bool,
}

/// The answer to `GET /changes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Feed {
    /// Only to be copied into the next request.
    pub tag: String,
    pub workspaces: Vec<Head>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Head {
    pub id: String,
    /// The highest number of an item or question the asker can see.
    pub seq: i64,
}

/// Up to which sequence number client and server still agree. `i64::MAX` when both share the same
/// history.
pub fn shared_until(ours: &[Epoch], theirs: &[Epoch]) -> i64 {
    let common = ours
        .iter()
        .zip(theirs)
        .take_while(|(a, b)| a.id == b.id)
        .count();
    let next = |chain: &[Epoch]| chain.get(common).map_or(i64::MAX, |epoch| epoch.seq);
    next(ours).min(next(theirs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(list: &[(&str, i64)]) -> Vec<Epoch> {
        list.iter()
            .map(|&(id, seq)| Epoch { id: id.into(), seq })
            .collect()
    }

    #[test]
    fn a_restart_keeps_everything_up_to_the_new_start() {
        let before = chain(&[("a", 0)]);
        let after = chain(&[("a", 0), ("b", 500)]);
        assert_eq!(shared_until(&after, &before), 500);
        assert_eq!(shared_until(&after, &after), i64::MAX);
    }

    #[test]
    fn a_restored_server_shares_only_what_both_histories_have() {
        let client = chain(&[("a", 0), ("b", 500)]);
        let server = chain(&[("a", 0), ("c", 300)]);
        assert_eq!(shared_until(&server, &client), 300);
    }

    #[test]
    fn unrelated_histories_share_nothing() {
        let client = chain(&[("x", 0)]);
        let server = chain(&[("y", 0)]);
        assert_eq!(shared_until(&server, &client), 0);
    }
}
