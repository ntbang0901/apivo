//! Compiles every JavaScript file of the crate to bytecode, so running a script no longer parses
//! source.

use std::{
    env,
    error::Error,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use rquickjs::{CatchResultExt, Context, Module, Runtime, WriteOptions};

fn main() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let context = Context::full(&Runtime::new()?)?;
    let mut table = String::from("static BUNDLES: &[(&str, &[u8])] = &[\n");
    let mut files = vec![];
    for (dir, prefix) in [("js/src", ""), ("js/vendor", "vendor/")] {
        println!("cargo:rerun-if-changed={dir}");
        collect(Path::new(dir), prefix, &mut files)?;
    }
    // bundle.rs looks entries up by binary search.
    files.sort();
    for (name, path) in &files {
        let source = fs::read_to_string(path)?;
        // npm libraries treat process as a built-in variable. A script may have deleted or
        // overwritten the global of that name.
        let process = if name.starts_with("vendor/") {
            "const { process } = require('web/process');"
        } else {
            ""
        };
        let wrapped = format!(
            "export default (function (module, exports, require, native) {{{process}{source}\n}});"
        );
        let bytes = context.with(|ctx| {
            Module::declare(ctx.clone(), name.as_str(), wrapped)
                .and_then(|module| {
                    module.write(WriteOptions {
                        strip_source: true,
                        ..Default::default()
                    })
                })
                .catch(&ctx)
                .map_err(|e| format!("{}: {e}", path.display()))
        })?;
        let file = out.join(format!("{}.qbc", name.replace('/', "-")));
        fs::write(&file, bytes)?;
        writeln!(
            table,
            "    ({name:?}, include_bytes!({:?})),",
            file.display().to_string()
        )?;
    }
    table.push_str("];\n");
    fs::write(out.join("bundles.rs"), table)?;
    println!("cargo:rerun-if-changed=build.rs");
    Ok(())
}

fn collect(
    dir: &Path,
    prefix: &str,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid file name")?;
        if path.is_dir() {
            collect(&path, &format!("{prefix}{stem}/"), files)?;
        } else if path.extension().is_some_and(|e| e == "js") {
            files.push((format!("{prefix}{stem}"), path));
        }
    }
    Ok(())
}
