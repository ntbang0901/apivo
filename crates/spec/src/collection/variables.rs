use s1post_store::VariableDoc;
use serde_json::Value;

/// Biến của collection, không cái nào trùng tên.
#[derive(Default)]
pub(super) struct Variables {
    list: Vec<VariableDoc>,
    /// Ai đang giữ biến nào, để hỏi lại lần nữa vẫn ra đúng biến đó.
    owners: Vec<(String, String)>,
}

impl Variables {
    /// Tên biến dành cho `owner`. Tên `wanted` đã có chủ khác thì thêm `suffix`, rồi tới số.
    pub fn claim(&mut self, owner: &str, wanted: &str, suffix: &str, new: VariableDoc) -> String {
        if let Some((_, name)) = self.owners.iter().find(|(known, _)| known == owner) {
            return name.clone();
        }
        let long = format!("{wanted}{suffix}");
        let numbered = (2..).map(|number| format!("{long}{number}"));
        let name = [wanted.to_owned(), long.clone()]
            .into_iter()
            .chain(numbered)
            .find(|name| self.list.iter().all(|one| one.name != *name))
            .unwrap_or_default();
        self.owners.push((owner.to_owned(), name.clone()));
        self.list.push(VariableDoc {
            name: name.clone(),
            ..new
        });
        name
    }

    pub fn set(&mut self, name: &str, value: &str) {
        if let Some(one) = self.list.iter_mut().find(|one| one.name == name) {
            one.value = Some(value.into());
        }
    }

    /// Giá trị hiện có, trống khi chưa có.
    pub fn text(&self, name: &str) -> &str {
        let one = self.list.iter().find(|one| one.name == name);
        let value = one.and_then(|one| one.value.as_ref()?.as_str());
        value.unwrap_or_default()
    }

    pub fn take(&mut self) -> Vec<VariableDoc> {
        std::mem::take(&mut self.list)
    }
}

pub(super) fn plain(value: &str, description: &str) -> VariableDoc {
    VariableDoc {
        value: Some(Value::String(value.to_owned())),
        description: description.to_owned(),
        ..VariableDoc::default()
    }
}

/// Biến bí mật chưa có giá trị, chờ người dùng điền.
pub(super) fn secret(description: &str) -> VariableDoc {
    VariableDoc {
        secret: true,
        description: description.to_owned(),
        ..VariableDoc::default()
    }
}

/// Bỏ những ký tự làm hỏng `{{tên}}` và `:tên`.
pub(super) fn clean_name(name: &str) -> String {
    let fits = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let clean: String = name
        .chars()
        .map(|c| if fits(c) { c } else { '_' })
        .collect();
    match clean.trim_matches('_') {
        "" => "value".to_owned(),
        // Dấu gạch ở đầu là một phần của tên, trừ khi nó thay cho ký tự lạ.
        _ if fits(name.chars().next().unwrap_or('+')) => clean.trim_end_matches('_').to_owned(),
        inner => inner.to_owned(),
    }
}

/// `petstore auth` thành `PetstoreAuth`, để nối vào sau một tên khác.
pub(super) fn pascal(name: &str) -> String {
    let words = name.split(|c: char| !c.is_alphanumeric());
    words
        .flat_map(|word| {
            let mut letters = word.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            first.chain(letters).collect::<Vec<_>>()
        })
        .collect()
}
