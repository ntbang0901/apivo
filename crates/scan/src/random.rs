//! Chuỗi ngẫu nhiên dài, thường là khóa dù không đúng dạng của ai.

const SHORTEST: usize = 24;
/// Dài hơn thì thường là dữ liệu mã base64 chứ không phải khóa.
const LONGEST: usize = 200;
/// Số bit ngẫu nhiên trên mỗi ký tự. Chữ tiếng Anh và đường dẫn thường dưới mức này.
const ENTROPY: f64 = 3.6;

/// Phải có cả chữ hoa, chữ thường và số: mã băm hệ 16 và UUID vì thế không bị tính.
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

/// Mã do máy đặt cho một phiên hay một người dùng: chuỗi ngẫu nhiên dài bao nhiêu cũng được, hay mã
/// hệ 16.
pub fn is_id(value: &str) -> bool {
    let has = |kind: fn(&u8) -> bool| value.bytes().any(|byte| kind(&byte));
    let is_hex = value.len() >= SHORTEST
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        && has(u8::is_ascii_digit)
        && has(u8::is_ascii_alphabetic);
    is_hex || is_random(value.get(..LONGEST).unwrap_or(value))
}

/// Số lần đổi giữa chữ hoa, chữ thường và số. Chuỗi ngẫu nhiên đổi ở hơn nửa số chỗ, còn tên ghép
/// như `GetUserByIdentifierV2` chỉ đổi ở đầu mỗi chữ.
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
