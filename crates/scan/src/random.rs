//! Long random strings, usually keys even when they match nobody's format.

const SHORTEST: usize = 24;
/// Anything longer is usually base64 data rather than a key.
const LONGEST: usize = 200;
/// Bits of randomness per character. English text and paths usually stay below this.
const ENTROPY: f64 = 3.6;

/// Needs upper case, lower case and digits, so hex hashes and UUIDs do not count.
pub fn is_random(value: &str) -> bool {
    let length = value.len();
    let has = |kind: fn(&u8) -> bool| value.bytes().any(|byte| kind(&byte));
    (SHORTEST..=LONGEST).contains(&length)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-+/=.~".contains(&byte))
        && has(u8::is_ascii_uppercase)
        && has(u8::is_ascii_lowercase)
        && has(u8::is_ascii_digit)
        && value.matches(['/', '.']).count() < 3
        && switches(value) * 12 >= length * 5
        && entropy(value) >= ENTROPY
}

/// An identifier a machine gave to a session or a user: a random string of any length, or a hex
/// identifier.
pub fn is_id(value: &str) -> bool {
    let has = |kind: fn(&u8) -> bool| value.bytes().any(|byte| kind(&byte));
    let is_hex = value.len() >= SHORTEST
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        && has(u8::is_ascii_digit)
        && has(u8::is_ascii_alphabetic);
    is_hex || is_random(value.get(..LONGEST).unwrap_or(value))
}

/// How often upper case, lower case and digits switch. A random string switches at more than half the
/// positions, a compound name such as `GetUserByIdentifierV2` only where each word starts.
fn switches(value: &str) -> usize {
    let kind = |byte: u8| match byte {
        b'a'..=b'z' => 0,
        b'A'..=b'Z' => 1,
        b'0'..=b'9' => 2,
        _ => 3,
    };
    let pairs = value.bytes().zip(value.bytes().skip(1));
    pairs.filter(|(a, b)| kind(*a) != kind(*b)).count()
}

fn entropy(value: &str) -> f64 {
    let mut counts = [0u32; 256];
    value
        .bytes()
        .for_each(|byte| counts[usize::from(byte)] += 1);
    let length = value.len() as f64;
    let share = |count: &u32| f64::from(*count) / length;
    counts
        .iter()
        .filter(|count| **count > 0)
        .map(|count| -share(count) * share(count).log2())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_mixed_strings_count() {
        assert!(is_random("q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5"));
        for value in [
            "q7Rm2Kx9",
            "d41d8cd98f00b204e9800998ecf8427e",
            "550e8400-e29b-41d4-a716-446655440000",
            "GetCustomerOrdersByIdentifierVersion2",
            "application/vnd.api+json;charset=utf-8",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X)",
            "/api/v2/Users/Orders/Items2",
        ] {
            assert!(!is_random(value), "{value}");
        }
    }
}
