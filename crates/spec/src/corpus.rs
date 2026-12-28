//! Import many real specs and compare request counts, sample bodies and addresses. The specs are not in the repo, so
//! the test only runs when `S1POST_SPECS` points to the folder holding them.

use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::Instant,
};

use s1post_exchange::{Beside, Bundle, Chosen, Source};
use s1post_store::{BodyKind, Doc, RequestDoc, Tree};

use crate::{
    files::Files,
    model::is_json,
    openapi, raml,
    refs::Refs,
    schema::{Sampler, Schemas, Side},
};

struct Dir(PathBuf);

impl Beside for Dir {
    fn read(&self, reference: &str) -> io::Result<Vec<u8>> {
        fs::read(self.0.join(reference))
    }
}

#[derive(Default)]
struct Total {
    files: usize,
    read: usize,
    operations: usize,
    requests: usize,
    samples: usize,
    valid: usize,
    addresses: usize,
    parsed: usize,
}

#[test]
#[ignore = "needs the folder of real specs in S1POST_SPECS"]
fn real_specs_are_imported_whole() {
    let Some(dir) = std::env::var_os("S1POST_SPECS") else {
        return;
    };
    let mut paths = vec![];
    spec_files(Path::new(&dir), &mut paths);
    paths.sort();
    let mut total = Total::default();
    let mut rules: BTreeMap<String, usize> = BTreeMap::new();
    for path in &paths {
        let bytes = fs::read(path).unwrap();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let source = Source {
            name: &name,
            bytes: &bytes,
        };
        let Some(format) = crate::formats().iter().find(|one| one.recognizes(&source)) else {
            continue;
        };
        total.files += 1;
        let beside = Dir(path.parent().unwrap().to_owned());
        let options = serde_json::Map::new();
        let start = Instant::now();
        let read = format.read(&source, &Chosen::new(format.options(), &options), &beside);
        let time = start.elapsed();
        let bundle = match read {
            Ok(bundle) => bundle,
            Err(error) => {
                println!("FAILED {} {error} {:?}", short(path, &dir), error.at);
                continue;
            }
        };
        total.read += 1;
        let requests = requests(&bundle);
        let operations = operations_in(&bytes, &beside, format.id(), &mut total, &mut rules, path);
        total.requests += requests.len();
        if operations != requests.len() {
            println!(
                "MISMATCH {} {operations} operations, {} requests",
                short(path, &dir),
                requests.len()
            );
        }
        let mut ids = HashSet::new();
        bundle.collections[0].visit(&mut |tree| {
            if !ids.insert(tree.id.clone()) {
                println!("DUPLICATE ID {} {}", short(path, &dir), tree.doc.name());
            }
        });
        for request in &requests {
            total.addresses += 1;
            match filled(request, &bundle).parse::<url::Url>() {
                Ok(_) => total.parsed += 1,
                Err(error) => println!("ADDRESS {} {} {error}", short(path, &dir), request.url),
            }
            if request.body.kind == BodyKind::Xml {
                let mut reader = quick_xml::Reader::from_str(&request.body.text);
                while !matches!(reader.read_event(), Ok(quick_xml::events::Event::Eof)) {
                    if let Err(error) = reader.read_event() {
                        println!("XML {} {} {error}", short(path, &dir), request.name);
                        break;
                    }
                }
            }
        }
        println!(
            "{:>6} ms {:>5} requests {:>4} notes  {}",
            time.as_millis(),
            requests.len(),
            bundle.notes.len(),
            short(path, &dir)
        );
        if std::env::var_os("S1POST_NOTES").is_some() {
            for note in &bundle.notes {
                println!("    [{}] {}", note.place, note.text);
            }
        }
    }
    println!(
        "read {}/{} files, {} operations, {} requests, valid samples {}/{}, correct addresses {}/{}",
        total.read,
        total.files,
        total.operations,
        total.requests,
        total.valid,
        total.samples,
        total.parsed,
        total.addresses
    );
    for (rule, count) in rules {
        println!("{count:>6} {rule}");
    }
}

fn short(path: &Path, dir: &std::ffi::OsStr) -> String {
    path.strip_prefix(dir).unwrap_or(path).display().to_string()
}

fn spec_files(dir: &Path, found: &mut Vec<PathBuf>) {
    if dir.is_file() {
        found.push(dir.to_owned());
        return;
    }
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            spec_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|end| end == "json" || end == "yaml" || end == "yml" || end == "raml")
        {
            found.push(path);
        }
    }
}

/// Count directly on the file, and try every JSON schema the operations use.
fn operations_in(
    bytes: &[u8],
    beside: &Dir,
    format: &str,
    total: &mut Total,
    rules: &mut BTreeMap<String, usize>,
    path: &Path,
) -> usize {
    let files = if format == "raml" {
        let mut files = Files::alone(bytes, beside).unwrap();
        raml::convert(&mut files, beside).unwrap();
        files
    } else {
        Files::load(bytes, beside).unwrap()
    };
    let refs = Refs::new(&files);
    let api = openapi::read(&refs);
    let methods = [
        "get", "put", "post", "delete", "options", "head", "patch", "trace",
    ];
    let paths = files
        .root()
        .get("paths")
        .map(|all| all.entries())
        .unwrap_or_default();
    let count = paths
        .iter()
        .filter(|(path, _)| !path.starts_with("x-"))
        .filter_map(|(_, item)| refs.follow(item).ok())
        .flat_map(|item| item.entries())
        .filter(|(name, _)| methods.contains(&&**name))
        .count();
    total.operations += count;
    let schemas = Schemas::new(refs);
    for operation in &api.operations {
        let bodies = operation.body.iter().flat_map(|body| &body.contents);
        let bodies = bodies.map(|content| (content, Side::Request));
        let answers = operation.responses.iter().flat_map(|one| &one.contents);
        let answers = answers.map(|content| (content, Side::Response));
        for (content, side) in bodies.chain(answers) {
            let Some(schema) = content.schema.filter(|_| is_json(&content.kind())) else {
                continue;
            };
            let value = Sampler::new(&schemas, side, false).sample(schema);
            total.samples += 1;
            match schemas.check(&value, schema, side) {
                Ok(()) => total.valid += 1,
                Err(error) => {
                    let count = rules.entry(error.rule.to_owned()).or_default();
                    *count += 1;
                    if *count <= 12 {
                        println!(
                            "SAMPLE {} {} {} {side:?} {} at {}",
                            path.file_name().unwrap_or_default().to_string_lossy(),
                            operation.method,
                            operation.path,
                            error.rule,
                            error.path.join(".")
                        );
                    }
                }
            }
        }
    }
    count
}

fn requests(bundle: &Bundle) -> Vec<RequestDoc> {
    let mut found = vec![];
    let mut take = |tree: &Tree| {
        if let Doc::Request(doc) = tree.doc.as_ref() {
            found.push((**doc).clone());
        }
    };
    for child in &bundle.collections[0].children {
        let own = ["Webhooks", "Callbacks"].map(|key| {
            s1post_store::id_from(&format!("{} folder {key}", bundle.collections[0].id))
        });
        if !own.contains(&child.id) {
            child.visit(&mut take);
        }
    }
    found
}

/// The address after replacing every variable and every `:name` segment.
fn filled(request: &RequestDoc, bundle: &Bundle) -> String {
    let Doc::Collection(collection) = bundle.collections[0].doc.as_ref() else {
        return String::new();
    };
    let mut url = request.url.clone();
    for _ in 0..3 {
        for one in &collection.variables {
            let value = one
                .value
                .as_ref()
                .and_then(|value| value.as_str())
                .unwrap_or("x");
            url = url.replace(&format!("{{{{{}}}}}", one.name), value);
        }
    }
    if url.contains("{{") {
        return format!("unresolved variable: {url}");
    }
    url
}
