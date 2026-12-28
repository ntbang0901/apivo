//! Whether the server asked for a client certificate during the handshake. OpenSSL only reports this
//! through a callback, which the `openssl` crate does not wrap.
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

/// A flag that travels with the connection: `SSL` owns it, so the callback can always write to it.
fn index() -> Result<Index<Ssl, Arc<AtomicBool>>, ErrorStack> {
    static INDEX: OnceLock<Index<Ssl, Arc<AtomicBool>>> = OnceLock::new();
    if let Some(index) = INDEX.get() {
        return Ok(*index);
    }
    let index = Ssl::new_ex_index()?;
    Ok(*INDEX.get_or_init(|| index))
}

unsafe extern "C" fn mark(_: *mut c_void, flag: *mut c_void) -> c_int {
    // SAFETY: `flag` is the address of the flag inside the `Arc` the calling connection still holds.
    let flag = unsafe { &*flag.cast::<AtomicBool>() };
    flag.store(true, Ordering::Relaxed);
    // 1 means carry on with the certificate already set, if any.
    1
}

/// Attaches to a connection about to shake hands.
pub(super) fn watch(ssl: &mut Ssl) -> Result<(), ErrorStack> {
    let flag = Arc::new(AtomicBool::new(false));
    let address = Arc::as_ptr(&flag).cast_mut().cast::<c_void>();
    ssl.set_ex_data(index()?, flag);
    // SAFETY: `ssl` is a live pointer, and `address` lives exactly as long because `SSL` holds the `Arc`.
    unsafe { SSL_set_cert_cb(ssl.as_ptr().cast(), Some(mark), address) };
    Ok(())
}

pub(super) fn asked(ssl: &SslRef) -> bool {
    let flag = index().ok().and_then(|index| ssl.ex_data(index));
    flag.is_some_and(|flag| flag.load(Ordering::Relaxed))
}
