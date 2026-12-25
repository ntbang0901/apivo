//! Những hàm Rust mà phần JavaScript của crate gọi được. Script của người dùng không thấy chúng.

use std::rc::Rc;

use chrono::{DateTime, Offset};
use chrono_tz::Tz;
use rquickjs::{ArrayBuffer, Coerced, Ctx, Exception, Function, Object, function::IntoJsFunc};
use serde_json::Value;

use crate::{LogLevel, ScriptError, TestStatus, assets, decode, session::Session, wire};

pub(crate) fn object<'js>(ctx: &Ctx<'js>, session: &Rc<Session>) -> rquickjs::Result<Object<'js>> {
    let native = Object::new(ctx.clone())?;
    install_output(&native, session)?;
    install_work(&native, session)?;
    install_bytes(&native, session)?;
    set(&native, "load", |ctx: Ctx<'js>, name: String| {
        assets::load(&ctx, &name)?
            .ok_or_else(|| Exception::throw_internal(&ctx, &format!("thiếu file {name}")))
    })?;
    set(&native, "uuid", |ctx: Ctx<'js>| {
        decode::uuid().map_err(|error| Exception::throw_internal(&ctx, &error.to_string()))
    })?;
    set(&native, "zoneOffset", |zone: String, time_ms: f64| {
        zone_offset(&zone, time_ms)
    })?;
    let dynamic = session.dynamic.clone();
    set(&native, "dynamic", move |name: Coerced<String>| {
        dynamic(&name.0)
    })?;
    Ok(native)
}

/// Số giây múi giờ đi trước UTC ở thời điểm đó. `None` khi không có múi giờ này.
fn zone_offset(zone: &str, time_ms: f64) -> Option<i32> {
    let zone: Tz = zone.parse().ok()?;
    #[allow(clippy::cast_possible_truncation)]
    let time = DateTime::from_timestamp_millis(time_ms as i64)?;
    Some(time.with_timezone(&zone).offset().fix().local_minus_utc())
}

fn set<'js, P>(
    native: &Object<'js>,
    name: &str,
    run: impl IntoJsFunc<'js, P> + 'js,
) -> rquickjs::Result<()> {
    native.set(name, Function::new(native.ctx().clone(), run)?)
}

fn install_output<'js>(native: &Object<'js>, session: &Rc<Session>) -> rquickjs::Result<()> {
    let own = Rc::clone(session);
    set(native, "console", move |level: String, values: String| {
        let level = match &*level {
            "info" => LogLevel::Info,
            "warn" => LogLevel::Warn,
            "error" => LogLevel::Error,
            "debug" => LogLevel::Debug,
            _ => LogLevel::Log,
        };
        let values: Vec<Value> = wire::parse(&values).unwrap_or_else(|_| vec![values.into()]);
        own.host.console(level, values);
    })?;
    let own = Rc::clone(session);
    set(native, "clearConsole", move || own.host.console_clear())?;
    let own = Rc::clone(session);
    set(
        native,
        "test",
        move |index: u32, name: String, status: String, error: Vec<String>| {
            let status = match (&*status, <[String; 3]>::try_from(error)) {
                ("skipped", _) => TestStatus::Skipped,
                (_, Ok([name, message, stack])) => TestStatus::Failed(ScriptError {
                    name,
                    message,
                    stack: Some(stack),
                }),
                _ => TestStatus::Passed,
            };
            own.add_test(index, name, status);
        },
    )
}

fn install_work<'js>(native: &Object<'js>, session: &Rc<Session>) -> rquickjs::Result<()> {
    let own = Rc::clone(session);
    set(
        native,
        "startTimer",
        move |id: u32, wait_ms: f64, may_run_forever: bool| {
            own.start_timer(id, wait_ms, may_run_forever);
        },
    )?;
    let own = Rc::clone(session);
    set(native, "stopTimer", move |id: u32| {
        own.timers.borrow_mut().stop(id);
    })?;
    let own = Rc::clone(session);
    set(native, "unrefTimer", move |id: u32| {
        own.timers.borrow_mut().unref(id);
    })?;
    let own = Rc::clone(session);
    set(native, "isMemoryFull", move || own.memory.is_exhausted())?;
    let own = Rc::clone(session);
    set(native, "skipRequest", move || own.control.skip())?;
    let own = Rc::clone(session);
    set(
        native,
        "call",
        move |ctx: Ctx<'js>, kind: String, payload: String| {
            own.call(&kind, &payload)
                .map_err(|error| Exception::throw_type(&ctx, &error.to_string()))
        },
    )
}

fn copy(buffer: &ArrayBuffer) -> Vec<u8> {
    // SAFETY: byte được chép ra ngay, không có mã JavaScript nào chạy xen giữa để sửa hay tách vùng nhớ này.
    #[allow(unsafe_code)]
    let bytes = unsafe { buffer.as_bytes() };
    bytes.unwrap_or_default().to_vec()
}

fn install_bytes<'js>(native: &Object<'js>, session: &Rc<Session>) -> rquickjs::Result<()> {
    let own = Rc::clone(session);
    set(native, "bodyBytes", move |ctx: Ctx<'js>, id: u32| {
        ArrayBuffer::new_copy(ctx, own.body(id))
    })?;
    let own = Rc::clone(session);
    set(native, "bodyText", move |id: u32, charset: String| {
        decode::text(&own.body(id), &charset)
    })?;
    let own = Rc::clone(session);
    set(native, "dropBody", move |id: u32| own.drop_body(id))?;
    set(
        native,
        "decode",
        |bytes: ArrayBuffer<'js>, charset: String| decode::text(&copy(&bytes), &charset),
    )?;
    set(native, "base64", |bytes: ArrayBuffer<'js>| {
        decode::base64(&copy(&bytes))
    })?;
    set(native, "atob", |text: String| decode::atob(&text))?;
    set(native, "btoa", |text: String| decode::btoa(&text))
}
