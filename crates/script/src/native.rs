//! The Rust functions the crate's JavaScript can call. User scripts do not see them.

use std::rc::Rc;

use apivo_core::Variable;
use bytes::Bytes;
use jiff::{Timestamp, tz::TimeZone};
use rquickjs::{
    ArrayBuffer, Coerced, Ctx, Exception, Function, Object,
    context::EvalOptions,
    function::{IntoJsFunc, Opt},
};
use serde_json::Value;

use crate::{
    DynamicVariables, LogLevel, ScriptError, TestResult, TestStatus, assets, decode, expression,
    session::Session, wire, worker::Shared,
};

/// Functions independent of which script is running.
pub(crate) fn shared<'js>(
    ctx: &Ctx<'js>,
    shared: &Rc<Shared>,
    dynamic: &DynamicVariables,
) -> rquickjs::Result<Object<'js>> {
    let native = Object::new(ctx.clone())?;
    install_bytes(&native, shared)?;
    set(&native, "load", |ctx: Ctx<'js>, name: String| {
        assets::load(&ctx, &name)?
            .ok_or_else(|| Exception::throw_internal(&ctx, &format!("missing file {name}")))
    })?;
    set(&native, "uuid", |ctx: Ctx<'js>| {
        decode::uuid().map_err(|error| Exception::throw_internal(&ctx, &error.to_string()))
    })?;
    set(&native, "randomWord", |ctx: Ctx<'js>| {
        getrandom::u32()
            .map(u32::cast_signed)
            .map_err(|error| Exception::throw_internal(&ctx, &error.to_string()))
    })?;
    set(&native, "zoneOffset", |zone: String, time_ms: f64| {
        zone_offset(&zone, time_ms)
    })?;
    set(&native, "zoneNames", |zone: String, time_ms: f64| {
        zone_names(&zone, time_ms)
    })?;
    set(&native, "localZone", apivo_dynamic::local_zone)?;
    let dynamic = dynamic.clone();
    set(&native, "dynamic", move |name: Coerced<String>| {
        dynamic(&name.0)
    })?;
    set(&native, "expressionNames", |text: String| {
        expression::names(&text)
    })?;
    set(
        &native,
        "expression",
        |text: String, values: Vec<Option<String>>| expression::value(&text, values),
    )?;
    let own = Rc::clone(shared);
    set(&native, "isMemoryFull", move || own.memory.is_exhausted())?;
    let own = Rc::clone(shared);
    set(&native, "memoryProblem", move || own.memory.problem())?;
    Ok(native)
}

/// Functions belonging to one script. After the script they do nothing.
pub(crate) fn script<'js>(ctx: &Ctx<'js>, session: &Rc<Session>) -> rquickjs::Result<Object<'js>> {
    let native = Object::new(ctx.clone())?;
    install_output(&native, session)?;
    install_work(&native, session)?;
    install_mock(&native, session)?;
    Ok(native)
}

/// The two functions mock code needs: immediate operations, and compiling a `require`d file.
fn install_mock<'js>(native: &Object<'js>, session: &Rc<Session>) -> rquickjs::Result<()> {
    let own = Rc::clone(session);
    set(
        native,
        "mock",
        move |ctx: Ctx<'js>, operation: String, bytes: Opt<ArrayBuffer<'js>>| {
            if own.is_closed() {
                return Ok("{}".to_owned());
            }
            let operation = wire::parse(&operation)
                .map_err(|error| Exception::throw_type(&ctx, &error.to_string()))?;
            let bytes = bytes.0.as_ref().map(|buffer| Bytes::from(copy(buffer)));
            match own.host.mock(operation, bytes) {
                Ok(value) => Ok(value.to_string()),
                Err(error) => Err(Exception::throw_message(&ctx, &error.message)),
            }
        },
    )?;
    set(
        native,
        "compile",
        |ctx: Ctx<'js>, file: String, code: String| {
            let mut options = EvalOptions::default();
            options.strict = false;
            options.filename = Some(file);
            ctx.eval_with_options::<Function<'js>, _>(code, options)
        },
    )
}

/// Seconds the zone is ahead of UTC at that moment. `None` when there is no such zone.
fn zone_offset(zone: &str, time_ms: f64) -> Option<i32> {
    let zone = TimeZone::get(zone).ok()?;
    Some(zone.to_offset(at(time_ms)).seconds())
}

/// An abbreviation such as `EST`, or `+07` when the zone has no name, then the full English name.
fn zone_names(zone: &str, time_ms: f64) -> Option<Vec<String>> {
    let found = TimeZone::get(zone).ok()?;
    let info = found.to_offset_info(at(time_ms));
    Some(vec![
        info.abbreviation().to_owned(),
        apivo_dynamic::zone_name(zone, info.offset().seconds() / 60),
    ])
}

/// JavaScript's `Date` goes beyond year 9999. The offset no longer changes from there on.
fn at(time_ms: f64) -> Timestamp {
    let far = if time_ms < 0.0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    #[allow(clippy::cast_possible_truncation)]
    Timestamp::from_millisecond(time_ms as i64).unwrap_or(far)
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
        if own.is_closed() {
            return;
        }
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
    set(native, "clearConsole", move || {
        if !own.is_closed() {
            own.host.console_clear();
        }
    })?;
    let own = Rc::clone(session);
    set(native, "textOf", move |scope: String, key: String| {
        own.text_of(&scope, &key)
    })?;
    let own = Rc::clone(session);
    set(native, "variableSet", move |json: String| {
        if let Ok([key, value, kind]) = wire::parse::<[String; 3]>(&json) {
            own.host.variable_set(Variable {
                kind: Some(kind),
                ..Variable::new(key, value)
            });
        }
    })?;
    let own = Rc::clone(session);
    set(
        native,
        "test",
        move |place: u32, index: u32, name: String, status: String, error: Vec<String>| {
            let status = match &*status {
                "skipped" => TestStatus::Skipped,
                "passed" => TestStatus::Passed,
                _ => TestStatus::Failed(failure(error)),
            };
            let result = TestResult {
                name,
                index,
                status,
            };
            own.add_test(place, result);
        },
    )
}

/// With anything missing it is still a failed test.
fn failure(parts: Vec<String>) -> ScriptError {
    let mut parts = parts.into_iter();
    ScriptError {
        name: parts.next().unwrap_or_else(|| "Error".into()),
        message: parts.next().unwrap_or_default(),
        stack: parts.next(),
    }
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
    set(native, "named", move |name: Coerced<String>| {
        own.host.named(&name.0)
    })?;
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
    // SAFETY: the bytes are copied at once, with no JavaScript running in between to change or detach this memory.
    #[allow(unsafe_code)]
    let bytes = unsafe { buffer.as_bytes() };
    bytes.unwrap_or_default().to_vec()
}

fn install_bytes<'js>(native: &Object<'js>, shared: &Rc<Shared>) -> rquickjs::Result<()> {
    let own = Rc::clone(shared);
    set(native, "bodyBytes", move |ctx: Ctx<'js>, id: u32| {
        ArrayBuffer::new_copy(ctx, own.bodies.borrow().get(id))
    })?;
    let own = Rc::clone(shared);
    set(native, "bodyText", move |id: u32, charset: String| {
        decode::text(&own.bodies.borrow().get(id), &charset).into_owned()
    })?;
    let own = Rc::clone(shared);
    set(native, "dropBody", move |id: u32| {
        own.bodies.borrow_mut().drop(id)
    })?;
    set(
        native,
        "decode",
        |bytes: ArrayBuffer<'js>, charset: String| {
            decode::text(&copy(&bytes), &charset).into_owned()
        },
    )?;
    set(native, "base64", |bytes: ArrayBuffer<'js>| {
        decode::base64(&copy(&bytes))
    })?;
    set(native, "atob", |text: String| decode::atob(&text))?;
    set(native, "btoa", |text: String| decode::btoa(&text))
}
