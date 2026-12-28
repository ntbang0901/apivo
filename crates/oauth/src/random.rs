use openssl::rand::rand_bytes;

use crate::OAuthError;

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Random URL-safe text, 6 bits per character.
pub fn random_text(length: usize) -> Result<String, OAuthError> {
    let mut bytes = vec![0; length];
    rand_bytes(&mut bytes).map_err(|error| {
        OAuthError::Invalid(format!(
            "the system could not generate random numbers: {error}"
        ))
    })?;
    let letter = |byte: u8| char::from(LETTERS[usize::from(byte % 64)]);
    Ok(bytes.into_iter().map(letter).collect())
}
