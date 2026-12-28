//! What this crate promises its caller: lazy loading, globals can be overwritten, and no further
//! way out is opened.

mod support;

use std::{
    collections::BTreeSet,
    io::Write as _,
    sync::{Arc, Mutex},
};

use rquickjs::{CatchResultExt, Context, Ctx, Runtime};
use support::{eval, run, run_in};

const GLOBAL_NAMES: &str = "Object.getOwnPropertyNames(globalThis)";

fn installed<R>(context: &Context, test: impl FnOnce(&Ctx<'_>) -> R) -> R {
    context.with(|ctx| {
        s1post_webapi::install(&ctx).catch(&ctx).unwrap();
        test(&ctx)
    })
}

fn text(ctx: &Ctx<'_>, source: &str) -> String {
    ctx.eval(source)
        .catch(ctx)
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}

#[test]
fn install_adds_exactly_the_documented_globals() {
    let context = support::context();
    let names = |ctx: &Ctx<'_>| -> BTreeSet<String> {
        ctx.eval::<Vec<String>, _>(GLOBAL_NAMES)
            .unwrap()
            .into_iter()
            .collect()
    };
    let before = context.with(|ctx| names(&ctx));
    let added: Vec<_> = installed(&context, |ctx| {
        names(ctx).difference(&before).cloned().collect()
    });
    let expected = "AbortController AbortSignal Blob Buffer ByteLengthQueuingStrategy CompressionStream CountQueuingStrategy \
        Crypto CryptoKey CustomEvent DecompressionStream Event EventTarget File FormData ReadableByteStreamController \
        ReadableStream ReadableStreamBYOBReader ReadableStreamBYOBRequest ReadableStreamDefaultController \
        ReadableStreamDefaultReader SubtleCrypto TextDecoder TextDecoderStream TextEncoder TextEncoderStream TransformStream \
        TransformStreamDefaultController URL URLSearchParams WritableStream WritableStreamDefaultController \
        WritableStreamDefaultWriter __s1postModules crypto process structuredClone";
    assert_eq!(
        added.join(" "),
        expected.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    for wanted in [
        "DOMException",
        "atob",
        "btoa",
        "queueMicrotask",
        "performance",
    ] {
        assert!(
            before.contains(wanted),
            "the engine no longer has {wanted}, so this crate has to provide it"
        );
    }
}

#[test]
fn install_loads_nothing_until_a_global_is_touched() {
    let context = support::context();
    installed(&context, |ctx| {
        let state = "['URL', 'crypto', 'Buffer', 'ReadableStream'].map(n => typeof Object.getOwnPropertyDescriptor(globalThis, n).get).join()";
        assert_eq!(text(ctx, state), "function,function,function,function");
    });
}

/// The environment resets built-in globals for each script by comparing getters, so the getter must
/// survive the first read.
#[test]
fn a_replaced_global_can_be_put_back() {
    let context = support::context();
    installed(&context, |ctx| {
        eval(
            ctx,
            "var original = Object.getOwnPropertyDescriptor(globalThis, 'URL'); URL.note = 'kept'; URL = 1;",
        );
        assert_eq!(text(ctx, "String(URL)"), "1");
        eval(ctx, "Object.defineProperty(globalThis, 'URL', original);");
        assert_eq!(text(ctx, "URL.note"), "kept");
    });
}

#[test]
fn a_global_keeps_its_identity_between_reads() {
    assert_eq!(
        run(
            "return [URL === URL, new URL('http://a') instanceof URL, crypto === crypto, Buffer === Buffer]"
        ),
        "[true, true, true, true]"
    );
}

#[test]
fn scripts_can_replace_globals_before_and_after_first_use() {
    let context = support::context();
    installed(&context, |ctx| {
        assert_eq!(
            text(
                ctx,
                "'use strict'; crypto = 'mine'; Blob = 5; crypto + Blob"
            ),
            "mine5"
        );
        assert_eq!(
            text(ctx, "'use strict'; new URL('http://a'); URL = 'x'; URL"),
            "x"
        );
        assert_eq!(
            text(ctx, "function Event() { return 7; } String(Event())"),
            "7"
        );
        assert_eq!(text(ctx, "let File = 'let'; File"), "let");
        assert_eq!(
            text(ctx, "delete globalThis.FormData; typeof FormData"),
            "undefined"
        );
    });
}

#[test]
fn replacing_globals_does_not_break_the_rest() {
    let body = "TextEncoder = TextDecoder = ReadableStream = TransformStream = Blob = process = null;
        const f = new File(['é'], 'a');
        return [await f.text(), hex(await crypto.subtle.digest('SHA-1', utf8('abc'))).slice(0, 8), (await f.stream().getReader().read()).value.length,
          require('util').format('%s', 1), typeof require('stream').Readable]";
    assert_eq!(run(body), r#"["é", "a9993e36", 2, "1", "function"]"#);
}

#[test]
fn existing_module_registry_is_extended() {
    let context = support::context();
    context.with(|ctx| {
        eval(
            &ctx,
            "globalThis.__s1postModules = { lodash: 1 }; globalThis.kept = __s1postModules;",
        )
    });
    installed(&context, |ctx| {
        assert_eq!(
            text(
                ctx,
                "String([kept === __s1postModules, kept.lodash, typeof kept.path, typeof kept['node:path']])"
            ),
            "true,1,function,function"
        );
    });
}

#[test]
fn module_registry_is_created_when_missing_and_stays_out_of_sight() {
    let context = support::context();
    installed(&context, |ctx| {
        assert_eq!(
            text(
                ctx,
                "Object.keys(__s1postModules).filter(n => !n.startsWith('node:')).join()"
            ),
            "assert,buffer,events,path,punycode,querystring,stream,string_decoder,timers,url,util"
        );
        assert_eq!(
            text(
                ctx,
                "String(Object.keys(globalThis).includes('__s1postModules'))"
            ),
            "false"
        );
    });
}

#[test]
fn install_does_not_touch_timers_or_console() {
    let context = support::context();
    installed(&context, |ctx| {
        assert_eq!(
            text(
                ctx,
                "[typeof setTimeout, typeof setInterval, typeof setImmediate, typeof console].join()"
            ),
            "undefined,undefined,undefined,undefined"
        );
    });
}

#[test]
fn timers_module_uses_the_functions_present_at_call_time() {
    assert_eq!(
        run(
            "const t = require('timers'); globalThis.setTimeout = (f, ms) => ms * 2; return [t.setTimeout(() => {}, 21), t.setTimeout.name]"
        ),
        r#"[42, "setTimeout"]"#
    );
}

#[test]
fn abort_timeout_does_not_keep_the_script_alive() {
    let body = "const seen = []; globalThis.setTimeout = Object.assign(() => 7, { unref: timer => seen.push(timer) }); AbortSignal.timeout(60000); return seen";
    assert_eq!(run(body), "[7]");
}

#[test]
fn scripts_find_no_way_out_of_the_sandbox() {
    let body = "const out = [];
        for (const name of ['fs', 'net', 'child_process', 'std', 'os', 'web/crypto/keys', 'vendor/util']) out.push(name in __s1postModules);
        for (const name of ['std', 'os', 'bjs', 'scriptArgs', 'fetch', 'native', 'load']) out.push(typeof globalThis[name]);
        out.push(await fail(() => import('std')), await fail(() => import('os')));
        out.push(Object.keys(process.env).length, process.versions.node, typeof process.binding, typeof process.exit);
        return out";
    let expected = r#"[false, false, false, false, false, false, false, "undefined", "undefined", "undefined", "undefined", "undefined", "undefined", "undefined", "ReferenceError", "ReferenceError", 0, undefined, "undefined", "undefined"]"#;
    assert_eq!(run(body), expected);
}

#[test]
fn secrets_of_a_key_that_cannot_be_exported_stay_hidden() {
    let body = "const k = await crypto.subtle.importKey('raw', utf8('top secret'), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
        const seen = [JSON.stringify(k), String(k), require('util').inspect(k, { showHidden: true }), Reflect.ownKeys(k).length, typeof k.data];
        return [seen, await fail(() => crypto.subtle.exportKey('jwk', k))]";
    assert_eq!(
        run(body),
        r#"[["{}", "[object CryptoKey]", "{}", 0, "undefined"], "DOMException InvalidAccessError 15"]"#
    );
}

#[test]
fn bad_rsa_exponents_are_refused_before_any_work() {
    let body = "const out = [];
        for (const e of [[], [0], [1], [4], [1, 0, 0], [1, 0, 0, 0, 0, 0, 0, 0, 1]]) {
          out.push(await fail(() => crypto.subtle.generateKey({ name: 'RSA-PSS', hash: 'SHA-256', modulusLength: 1024, publicExponent: new Uint8Array(e) }, true, ['sign'])));
        }
        return out";
    let expected = [r#""DOMException OperationError 0""#; 6].join(", ");
    assert_eq!(run(body), format!("[{expected}]"));
}

/// The Rust code behind is not covered by the script's memory limit, and a `panic` there loses the
/// script's whole result.
#[test]
fn absurd_crypto_sizes_are_refused_before_any_work() {
    let body = "const S = crypto.subtle, k = await S.importKey('raw', utf8('x'), 'PBKDF2', false, ['deriveBits']);
        const derive = (iterations, bits) => fail(() => S.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt: utf8('s'), iterations }, k, bits));
        const generate = length => fail(() => S.generateKey({ name: 'HMAC', hash: 'SHA-256', length }, true, ['sign']));
        return [await derive(4294967295, 256), await derive(2147483648, 256), await derive(1, 4294967288), await generate(4294967295)]";
    let expected = [r#""DOMException OperationError 0""#; 4].join(", ");
    assert_eq!(run(body), format!("[{expected}]"));
}

#[test]
fn a_load_that_ran_out_of_memory_can_be_retried() {
    let runtime = Runtime::new().unwrap();
    let context = Context::full(&runtime).unwrap();
    installed(&context, |_| ());
    // Enough to start loading, not enough to finish.
    runtime.set_memory_limit(runtime.memory_usage().malloc_size as usize + 60 * 1024);
    context.with(|ctx| {
        assert_eq!(
            text(&ctx, "try { ReadableStream; 'loaded' } catch { 'broken' }"),
            "broken"
        );
    });
    runtime.set_memory_limit(0);
    context.with(|ctx| {
        assert_eq!(
            text(&ctx, "typeof new ReadableStream().getReader"),
            "function"
        )
    });
}

#[test]
fn an_error_in_a_listener_surfaces_as_an_unhandled_rejection() {
    let runtime = Runtime::new().unwrap();
    let context = Context::full(&runtime).unwrap();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    runtime.set_host_promise_rejection_tracker(Some(Box::new(move |_, _, reason, handled| {
        let message = reason
            .as_exception()
            .and_then(|e| e.message())
            .unwrap_or_default();
        log.lock().unwrap().push((message, handled));
    })));
    let body = "const t = new EventTarget(); let n = 0; t.addEventListener('a', () => { throw new Error('broken'); }); t.addEventListener('a', () => n++);
        return [t.dispatchEvent(new Event('a')), n]";
    assert_eq!(run_in(&context, body), "[true, 1]");
    assert_eq!(*seen.lock().unwrap(), [("broken".to_owned(), false)]);
}

#[test]
fn a_decompression_bomb_hits_the_script_memory_limit() {
    let mut packed = flate2::write::GzEncoder::new(vec![], flate2::Compression::best());
    for _ in 0..200 {
        packed.write_all(&vec![0; 1024 * 1024]).unwrap();
    }
    let hex: String = packed
        .finish()
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let runtime = Runtime::new().unwrap();
    runtime.set_memory_limit(32 * 1024 * 1024);
    let context = Context::full(&runtime).unwrap();
    let body = format!(
        "let total = 0; const s = new Blob([unhex('{hex}')]).stream().pipeThrough(new DecompressionStream('gzip')); \
         return fail(async () => {{ for await (const c of s) total += c.length; }})"
    );
    let result = run_in(&context, &body);
    // Running out of memory right inside a microtask, the error may not make it back to the
    // script's Promise. QuickJS throws null when there is no room left to create even the error
    // object.
    let accepted = [
        "\"InternalError\"",
        "\"threw null\"",
        "MICROTASK InternalError: out of memory",
    ];
    assert!(accepted.contains(&result.as_str()), "{result}");
}

#[test]
fn every_context_of_a_runtime_has_dom_exception() {
    let runtime = Runtime::new().unwrap();
    for _ in 0..3 {
        let context = Context::full(&runtime).unwrap();
        let body = "return [await fail(() => atob('*')), await fail(() => crypto.subtle.digest('MD5', new Uint8Array())),
            await fail(() => structuredClone(Symbol())), AbortSignal.abort().reason instanceof DOMException, structuredClone({ a: 1 })]";
        let expected = r#"["DOMException InvalidCharacterError 5", "DOMException NotSupportedError 9", "DOMException DataCloneError 25", true, {a: 1}]"#;
        assert_eq!(run_in(&context, body), expected);
    }
}

#[test]
fn contexts_in_one_runtime_do_not_share_state() {
    let runtime = Runtime::new().unwrap();
    let (a, b) = (
        Context::full(&runtime).unwrap(),
        Context::full(&runtime).unwrap(),
    );
    installed(&a, |ctx| {
        eval(
            ctx,
            "URL.prototype.mark = 1; Buffer.mark = 1; new URL('http://a');",
        )
    });
    installed(&b, |ctx| {
        assert_eq!(text(ctx, "String([URL.prototype.mark, Buffer.mark])"), ",")
    });
}
