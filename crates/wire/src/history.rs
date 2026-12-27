use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Một lần server khởi động, và số thứ tự lúc đó.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Epoch {
    pub id: String,
    pub seq: i64,
}

/// Máy khách và server còn hiểu giống nhau tới số thứ tự nào. Hai bên cùng một lịch sử thì là
/// `i64::MAX`.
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
