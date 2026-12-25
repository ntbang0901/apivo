use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use s1post_auth::DigestMemory;

/// Nonce Digest đã nhận trong lần chạy, để request sau ký được ngay mà không phải gửi hai lần.
///
/// Nhớ riêng cho từng nơi khai báo auth như Postman, và riêng cho từng server: đem nonce của server
/// này ký cho server khác là đưa cho nó một chuỗi băm từ mật khẩu.
#[derive(Default)]
pub(crate) struct Logins(Mutex<HashMap<(String, String), DigestMemory>>);

impl Logins {
    pub fn at(&self, owner: &str, origin: String) -> DigestMemory {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.entry((owner.to_owned(), origin)).or_default().clone()
    }
}
