//! Các file `--export-*`: biến, collection và cookie sau khi chạy, để lần sau dùng tiếp.

use std::{path::PathBuf, time::SystemTime};

use s1post_model::{ScopeFile, scope_to_value};

use crate::{
    args::RunArgs,
    output::{self, Access, Place, Written},
    report::RunRecord,
    setup::Setup,
};

#[derive(Clone, Copy)]
enum Kind {
    Environment,
    Globals,
    Collection,
    CookieJar,
}

pub struct Exports<'a>(Vec<(Kind, Place<'a>)>);

impl<'a> Exports<'a> {
    /// `stem` là đầu tên file, dùng khi người dùng chỉ nói thư mục.
    pub fn choose(args: &'a RunArgs, stem: &str) -> Self {
        let globals = args.variables.globals.as_slice();
        let jar = args.network.cookie_jar.as_slice();
        let all = [
            (
                Kind::Environment,
                "environment",
                &args.export_environment,
                &args.variables.environment[..],
            ),
            (Kind::Globals, "globals", &args.export_globals, globals),
            (
                Kind::Collection,
                "collection",
                &args.export_collection,
                &args.collections[..],
            ),
            (
                Kind::CookieJar,
                "cookie-jar",
                &args.network.export_cookie_jar,
                jar,
            ),
        ];
        let chosen = all.into_iter().filter_map(|(kind, name, path, inputs)| {
            let place = Place {
                name: format!("--export-{name}"),
                path: output::inside(path.as_ref()?, &format!("{stem}-{name}.json")),
                may_replace: inputs.iter().map(PathBuf::as_path).collect(),
            };
            Some((kind, place))
        });
        Self(chosen.collect())
    }

    pub fn places(&self) -> impl Iterator<Item = Place<'a>> {
        self.0.iter().map(|(_, place)| place.clone())
    }

    pub fn write(&self, setup: &Setup, runs: &[RunRecord]) -> Written {
        let now = SystemTime::now();
        let mut written = Written::default();
        for (kind, place) in &self.0 {
            let value = match (kind, runs) {
                (Kind::Environment, _) => {
                    scope_to_value(&setup.environment, ScopeFile::Environment, now)
                }
                (Kind::Globals, _) => scope_to_value(&setup.globals, ScopeFile::Globals, now),
                (Kind::CookieJar, _) => setup.jar.to_json(),
                (Kind::Collection, [run]) => {
                    let mut collection = run.collection.clone();
                    collection.variables = run.scopes.collection.values.clone();
                    collection.to_value()
                }
                // Lệnh đã bị từ chối từ đầu khi có nhiều collection.
                (Kind::Collection, _) => continue,
            };
            // Biến và cookie thường chứa token.
            let saved = output::save(&place.path, Access::Private, format!("{value:#}\n"));
            written.add(place.path.clone(), saved);
        }
        written
    }
}
