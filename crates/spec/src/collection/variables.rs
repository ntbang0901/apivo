use s1post_store::VariableDoc;
use serde_json::Value;

/// Collection variables, all with distinct names.
#[derive(Default)]
pub(super) struct Variables {
    list: Vec<VariableDoc>,
    /// Who holds which variable, so that asking again gives the same one.
    owners: Vec<(String, String)>,
}

impl Variables {
    /// Variable name for `owner`. If another owner has `wanted`, add `suffix`, then a number.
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

    /// Current value, empty when there is none yet.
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

/// A secret variable with no value, waiting for the user.
pub(super) fn secret(description: &str) -> VariableDoc {
    VariableDoc {
        secret: true,
        description: description.to_owned(),
        ..VariableDoc::default()
    }
}

/// Remove characters that break `{{name}}` and `:name`.
pub(super) fn clean_name(name: &str) -> String {
    let fits = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let clean: String = name
        .chars()
        .map(|c| if fits(c) { c } else { '_' })
        .collect();
    match clean.trim_matches('_') {
        "" => "value".to_owned(),
        // A leading hyphen is part of the name unless it replaced a strange character.
        _ if fits(name.chars().next().unwrap_or('+')) => clean.trim_end_matches('_').to_owned(),
        inner => inner.to_owned(),
    }
}

/// `petstore auth` becomes `PetstoreAuth`, to be appended to another name.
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
