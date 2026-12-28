/// Prompts to answer before sending: `{{?OTP code}}`, `{{?Depot|HN|SG}}`, `{{?*Password}}`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub name: String,
    /// The prefilled value, written after `=`.
    pub default: Option<String>,
    /// Only one of these values may be picked. Empty means anything can be typed.
    pub options: Vec<String>,
    /// The typed text is not shown or remembered, and is masked everywhere.
    pub masked: bool,
}

impl Question {
    /// `text` is what follows `?`, without any function. `None` when there is no name.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (masked, text) = match text.trim_start().strip_prefix('*') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let mut parts = text.split('|').map(str::trim);
        let head = parts.next()?;
        let (name, default) = match head.split_once('=') {
            Some((name, value)) => (name.trim_end(), Some(value.trim_start().to_owned())),
            None => (head, None),
        };
        (!name.is_empty()).then(|| Self {
            name: name.to_owned(),
            default,
            options: parts
                .filter(|option| !option.is_empty())
                .map(str::to_owned)
                .collect(),
            masked,
        })
    }
}
