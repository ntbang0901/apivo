//! The `--export-*` files: variables, collection and cookies after a run, for use next time.

use std::{path::PathBuf, time::SystemTime};

use s1post_core::{Scope, Variable, value_to_text};
use s1post_model::{ScopeFile, scope_to_value};

use crate::{
    args::RunArgs,
    output::{self, Access, Place, Written},
    report::RunRecord,
    setup::Setup,
    workspace,
};

#[derive(Clone, Copy)]
enum Kind {
    Environment,
    Globals,
    Collection,
    CookieJar,
}

pub struct Exports<'a> {
    places: Vec<(Kind, Place<'a>)>,
    /// Environment, globals or collection taken from the workspace, so their secret values come from the
    /// machine's store and must not reach a file.
    kept: [bool; 3],
}

impl<'a> Exports<'a> {
    /// `stem` starts the file name, used when the user only names a folder.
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
            let given = path.as_ref()?;
            let path = output::inside(given, &format!("{stem}-{name}.json"));
            let place = Place {
                name: format!("--export-{name}"),
                is_ours: path != *given,
                path,
                may_replace: inputs.iter().map(PathBuf::as_path).collect(),
            };
            Some((kind, place))
        });
        let inside = |paths: &[PathBuf]| paths.iter().any(|path| workspace::is_inside(path));
        Self {
            places: chosen.collect(),
            kept: [
                inside(&args.variables.environment),
                inside(globals),
                inside(&args.collections),
            ],
        }
    }

    pub fn places(&self) -> impl Iterator<Item = Place<'a>> {
        self.places.iter().map(|(_, place)| place.clone())
    }

    pub fn write(&self, setup: &Setup, runs: &[RunRecord]) -> Written {
        let now = SystemTime::now();
        let mut written = Written::default();
        let [environment, globals, collections] = self.kept;
        let shown = |scope: &Scope, kept: bool| {
            let mut scope = scope.clone();
            if kept {
                blank(&mut scope.values);
            }
            scope
        };
        for (kind, place) in &self.places {
            let value = match (kind, runs) {
                (Kind::Environment, _) => {
                    let scope = shown(&setup.environment, environment);
                    scope_to_value(&scope, ScopeFile::Environment, now)
                }
                (Kind::Globals, _) => {
                    scope_to_value(&shown(&setup.globals, globals), ScopeFile::Globals, now)
                }
                (Kind::CookieJar, _) => setup.jar.to_json(),
                (Kind::Collection, [run]) => {
                    let mut collection = run.collection.clone();
                    collection.variables = shown(&run.scopes.collection, collections).values;
                    collection.to_value()
                }
                // The command is refused earlier when there are several collections.
                (Kind::Collection, _) => continue,
            };
            // Variables and cookies often hold tokens.
            let text = format!("{value:#}\n");
            written.add(if place.is_ours {
                output::save_new(&place.path, 1, Access::Private, |out| {
                    out.write_all(text.as_bytes())
                })
            } else {
                output::save(&place.path, Access::Private, text).map(|()| place.path.clone())
            });
        }
        written
    }
}

/// A reference to a vault item is not a secret, so it is kept.
fn blank(variables: &mut [Variable]) {
    let secrets = variables.iter_mut().filter(|variable| {
        let pointer = value_to_text(&variable.value).starts_with("{{vault:");
        variable.kind.as_deref() == Some("secret") && !pointer
    });
    for variable in secrets {
        variable.value = "".into();
    }
}
