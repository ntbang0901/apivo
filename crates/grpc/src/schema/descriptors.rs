//! Loads `FileDescriptorProto`s from a `.protoset` file or reflection: data from someone else's server, so it
//! may be incomplete, broken or use features the library cannot read yet.

use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
};

use prost::Message;
use prost_reflect::DescriptorPool;
use prost_types::{FileDescriptorProto, FileDescriptorSet};
use protox::file::{FileResolver, GoogleFileResolver};

use super::{Problem, Schema};

impl Schema {
    /// File `.protoset` (`FileDescriptorSet`).
    pub fn from_set(data: &[u8]) -> Result<Self, Vec<Problem>> {
        let set = FileDescriptorSet::decode(data)
            .ok()
            .filter(|set| !set.file.is_empty())
            .ok_or_else(|| {
                vec![Problem::about(
                    "",
                    "this file is not a protobuf descriptor set (protoset)",
                )]
            })?;
        Ok(Self::load(set.file))
    }

    /// Each encoded `FileDescriptorProto`, as reflection returns them.
    pub fn from_files(files: &[Vec<u8>]) -> Self {
        let decoded = files
            .iter()
            .filter_map(|data| FileDescriptorProto::decode(data.as_slice()).ok())
            .collect();
        Self::load(decoded)
    }

    fn load(files: Vec<FileDescriptorProto>) -> Self {
        let mut left: HashMap<String, FileDescriptorProto> = HashMap::new();
        for file in files {
            left.entry(file.name().to_owned()).or_insert(file);
        }
        let mut order = vec![];
        let mut seen = HashSet::new();
        let mut names: Vec<String> = left.keys().cloned().collect();
        names.sort();
        for name in names {
            sort(&name, &mut left, &mut seen, &mut order);
        }
        let mut loaded = Self::default();
        // Why each file could not be loaded.
        let mut broken: HashMap<String, String> = HashMap::new();
        for file in order {
            let name = file.name().to_owned();
            let failed = file.dependency.iter().find_map(|dep| broken.get(dep));
            let reason = match failed {
                Some(reason) => Some(reason.clone()),
                // Feeding an editions file to the library crashes it.
                None if file.syntax() == "editions" => Some(format!(
                    "{name} uses protobuf editions, which are not supported yet"
                )),
                None => add(&mut loaded.pool, file.clone()).err(),
            };
            let Some(reason) = reason else { continue };
            for service in &file.service {
                let package = file.package();
                let dot = if package.is_empty() { "" } else { "." };
                let full = format!("{package}{dot}{}", service.name());
                loaded.unusable.push(Problem::about(
                    &name,
                    format!("{full} cannot be used: {reason}"),
                ));
            }
            broken.insert(name, reason);
        }
        loaded
    }
}

/// Imported files come before the files importing them. A missing Google file is taken from the bundled copy.
fn sort(
    name: &str,
    left: &mut HashMap<String, FileDescriptorProto>,
    seen: &mut HashSet<String>,
    order: &mut Vec<FileDescriptorProto>,
) {
    if !seen.insert(name.to_owned()) {
        return;
    }
    let file = left.remove(name).or_else(|| {
        let known = GoogleFileResolver::new().open_file(name).ok()?;
        Some(known.file_descriptor_proto().clone())
    });
    let Some(file) = file else { return };
    for dep in &file.dependency {
        sort(dep, left, seen, order);
    }
    order.push(file);
}

fn add(pool: &mut DescriptorPool, file: FileDescriptorProto) -> Result<(), String> {
    let before = pool.clone();
    let name = file.name().to_owned();
    let added = catch_unwind(AssertUnwindSafe(|| pool.add_file_descriptor_proto(file)));
    match added {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => {
            *pool = before;
            Err(format!("the definition in {name} is broken: {error}"))
        }
        Err(_) => {
            *pool = before;
            Err(format!("the definition in {name} is broken"))
        }
    }
}
