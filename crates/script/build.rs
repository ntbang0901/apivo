//! Compiles the JavaScript in js/ into bytecode, so each script run does not parse the sources again.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use rquickjs::{CatchResultExt, Context, Module, Runtime, module::WriteOptions};

/// Code in js/src uses its own copies of these, so the framework keeps working when a script overwrites them.
const KEPT_GLOBALS: &str = "Array, ArrayBuffer, Boolean, Date, Error, FinalizationRegistry, JSON, Map, Math, \
     Number, Object, Promise, RegExp, Set, String, Symbol, SyntaxError, TypeError, Uint8Array, WeakMap";

fn main() {
    let js = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("js");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut files = vec![];
    for (folder, prefix) in [("src", "#"), ("vendor", "vendor/")] {
        let folder = js.join(folder);
        println!("cargo::rerun-if-changed={}", folder.display());
        collect(&folder, prefix, &mut files);
    }
    files.sort();

    let runtime = Runtime::new().expect("could not create QuickJS");
    let context = Context::full(&runtime).expect("could not create the context");
    let mut table = String::from("pub(crate) static MODULES: &[(&str, &[u8])] = &[\n");
    for (index, (name, path)) in files.iter().enumerate() {
        let source = fs::read_to_string(path).expect("could not read a JavaScript file");
        let target = out.join(format!("{index}.bin"));
        fs::write(&target, compile(&context, name, &source)).expect("could not write the bytecode");
        table.push_str(&format!("    ({name:?}, include_bytes!({target:?})),\n"));
    }
    table.push_str("];\n");
    fs::write(out.join("modules.rs"), table).expect("could not write the module table");
}

fn collect(folder: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(folder).expect("a JavaScript folder is missing") {
        let path = entry.expect("could not read the folder").path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            collect(&path, &format!("{prefix}{name}/"), files);
        } else if path.extension().is_some_and(|extension| extension == "js") {
            files.push((format!("{prefix}{name}"), path));
        }
    }
}

fn compile(context: &Context, name: &str, source: &str) -> Vec<u8> {
    context.with(|ctx| {
        let last = match name {
            "#boot" => format!("{{ {KEPT_GLOBALS} }} = globalThis, kept = {{ {KEPT_GLOBALS} }}"),
            _ if name.starts_with('#') => format!("{{ {KEPT_GLOBALS} }}"),
            // So the libraries' own warnings do not leak into the user's console.
            _ => "console".into(),
        };
        let wrapped =
            format!("export default (function (module, exports, require, {last}) {{{source}\n}});");
        let module = Module::declare(ctx.clone(), name, wrapped)
            .catch(&ctx)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        module
            .write(WriteOptions {
                strip_source: true,
                strip_debug: true,
                ..WriteOptions::default()
            })
            .expect("could not export the bytecode")
    })
}
