//! Definitions published at a link: downloads that file and the files it imports.

use std::collections::HashMap;

use s1post_grpc::{Schema, Sources};

use super::source::{MOST_FILES, is_set};
use crate::{ApiError, ctx::Ctx, domain::import::downloader};

/// Files downloaded from the link with their imports, relative to the link.
struct Fetched(HashMap<String, Vec<u8>>);

impl Sources for Fetched {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

/// The inner error is a sentence for the user.
pub(super) async fn download(ctx: &Ctx, link: &str) -> Result<Result<Vec<u8>, String>, ApiError> {
    let downloader = match downloader(ctx)? {
        Ok(downloader) => downloader,
        Err(reason) => return Ok(Err(reason)),
    };
    let (content, at) = match downloader.get(link).await {
        Ok(found) => found,
        Err(reason) => return Ok(Err(reason)),
    };
    let path = at.split(['?', '#']).next().unwrap_or_default();
    if is_set(path) {
        return Ok(Ok(content));
    }
    let (base, name) = path.rsplit_once('/').unwrap_or(("", path));
    let name = if name.ends_with(".proto") {
        name.to_owned()
    } else {
        "link.proto".to_owned()
    };
    let mut fetched = Fetched(HashMap::from([(name.clone(), content)]));
    loop {
        let problems = match Schema::compile(&fetched, std::slice::from_ref(&name), &[]) {
            Ok(schema) => return Ok(Ok(schema.to_set())),
            Err(problems) => problems,
        };
        let missing: Vec<String> = problems
            .iter()
            .filter_map(|problem| problem.missing.clone())
            .filter(|missing| !fetched.0.contains_key(missing))
            .collect();
        if missing.is_empty() || fetched.0.len() > MOST_FILES {
            let first = problems.into_iter().next().unwrap_or_default();
            return Ok(Err(first.text));
        }
        for file in missing {
            match downloader.get(&format!("{base}/{file}")).await {
                Ok((content, _)) => fetched.0.insert(file, content),
                Err(reason) => return Ok(Err(format!("could not download {file}: {reason}"))),
            };
        }
    }
}
