//! Comments written by hand in a YAML file. Reading the file into an item drops them, but Git still gets them.

/// The text after every `#` that starts a line or follows whitespace, with its byte position in the file. A `#`
/// inside a string counts too, so the caller drops what is already part of the item.
pub fn comments(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut start = 0;
    text.split_inclusive('\n').filter_map(move |line| {
        let at = start;
        start += line.len();
        let opens = |mark: usize| {
            line[..mark]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace)
        };
        let mark = line.match_indices('#').map(|(mark, _)| mark);
        let mark = mark.into_iter().find(|mark| opens(*mark))?;
        Some((at + mark + 1, line[mark + 1..].trim_end()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_mark_after_a_blank_opens_a_comment() {
        let text = "# đầu\nurl: https://a.vn/#b\r\nname: Sách # cuối\r\n  #\n";
        let found: Vec<_> = comments(text).collect();
        let said: Vec<_> = found.iter().map(|(_, said)| *said).collect();
        assert_eq!(said, [" đầu", " cuối", ""]);
        for (at, said) in found {
            assert!(text[at..].starts_with(said));
        }
    }
}
