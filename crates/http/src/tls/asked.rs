//! Server có hỏi chứng chỉ client trong lúc bắt tay không. OpenSSL chỉ báo việc này qua callback, mà
//! thư viện `openssl` chưa bọc nó.
#![allow(unsafe_code)]

use std::{
    ffi::{c_int, c_void},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use foreign_types::ForeignTypeRef;
use openssl::{
    error::ErrorStack,
    ex_data::Index,
    ssl::{Ssl, SslRef},
};

type Callback = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;

unsafe extern "C" {
    fn SSL_set_cert_cb(ssl: *mut c_void, callback: Option<Callback>, arg: *mut c_void);
}

/// Cờ đi theo kết nối: `SSL` giữ nó nên callback gọi lúc nào cũng còn chỗ để ghi.
fn index() -> Result<Index<Ssl, Arc<AtomicBool>>, ErrorStack> {
    static INDEX: OnceLock<Index<Ssl, Arc<AtomicBool>>> = OnceLock::new();
    if let Some(index) = INDEX.get() {
        return Ok(*index);
    }
    let index = Ssl::new_ex_index()?;
    Ok(*INDEX.get_or_init(|| index))
}

unsafe extern "C" fn mark(_: *mut c_void, flag: *mut c_void) -> c_int {
    // SAFETY: `flag` là địa chỉ của cờ trong `Arc` mà chính kết nối đang gọi còn giữ.
    let flag = unsafe { &*flag.cast::<AtomicBool>() };
    flag.store(true, Ordering::Relaxed);
    // 1 là đi tiếp với chứng chỉ đã đặt sẵn, nếu có.
    1
}

/// Gắn vào một kết nối sắp bắt tay.
pub(super) fn watch(ssl: &mut Ssl) -> Result<(), ErrorStack> {
    let flag = Arc::new(AtomicBool::new(false));
    let address = Arc::as_ptr(&flag).cast_mut().cast::<c_void>();
    ssl.set_ex_data(index()?, flag);
    // SAFETY: `ssl` là con trỏ còn sống, và `address` sống đúng bằng nó vì `SSL` giữ `Arc`.
    unsafe { SSL_set_cert_cb(ssl.as_ptr().cast(), Some(mark), address) };
    Ok(())
}

pub(super) fn asked(ssl: &SslRef) -> bool {
    let flag = index().ok().and_then(|index| ssl.ex_data(index));
    flag.is_some_and(|flag| flag.load(Ordering::Relaxed))
}
