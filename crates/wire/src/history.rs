use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Một lần server khởi động, và số thứ tự lúc đó.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Epoch {
    pub id: String,
    pub seq: i64,
}

/// Một bản cũ của phần tử, mới nhất đứng trước.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub seq: i64,
    /// Mili giây từ 1970.
    pub at: i64,
    /// Trống khi người xem không được biết.
    pub by: String,
    pub deleted: bool,
    /// Sai khi bản này chỉ đổi chỗ đứng.
    pub content_changed: bool,
}

/// Câu trả lời của `GET /changes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Feed {
    /// Chỉ chép lại ở lần hỏi sau.
    pub tag: String,
    pub workspaces: Vec<Head>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Head {
    pub id: String,
    /// Số lớn nhất của phần tử hay câu hỏi mà người hỏi thấy được.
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
