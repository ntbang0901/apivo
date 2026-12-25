/// Chuỗi chữ và số ngẫu nhiên, đủ mạnh để làm nonce khi ký.
pub(crate) fn text(length: usize) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789ab";
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).expect("hệ điều hành cấp được số ngẫu nhiên");
    bytes
        .into_iter()
        .map(|byte| LETTERS[usize::from(byte % 64)] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn has_the_asked_length_and_only_letters_and_digits() {
        let text = super::text(200);
        assert_eq!(text.len(), 200);
        assert!(text.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    }
}
