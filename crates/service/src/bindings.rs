//! Generates TypeScript types from the Rust types themselves, so the two cannot drift apart.

use std::{
    any::TypeId,
    collections::{BTreeMap, HashSet},
    fmt::Write,
};

use ts_rs::{Config, TS, TypeVisitor};

use crate::{ApiError, Envelope, domain};

const HEADER: &str = "// Generated from crates/service. Do not edit: run `pnpm bindings`.\n";

pub(crate) struct Signature {
    pub params: String,
    pub result: String,
}

pub(crate) struct Types {
    config: Config,
    seen: HashSet<TypeId>,
    found: BTreeMap<String, (TypeId, String)>,
}

impl Types {
    fn new() -> Self {
        Self {
            // Times and byte counts are below 2^53, so plain JavaScript numbers are enough.
            config: Config::new().with_large_int("number"),
            seen: HashSet::new(),
            found: BTreeMap::new(),
        }
    }

    pub fn signature<P: TS + 'static, R: TS + 'static>(&mut self) -> Signature {
        self.visit::<P>();
        self.visit::<R>();
        Signature {
            params: P::name(&self.config),
            result: R::name(&self.config),
        }
    }
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Trees and JSON contain themselves.
        if !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        // Only declared types have their own export; for `Vec` or `Option` the inner type is
        // enough.
        if T::output_path().is_some() {
            let name = T::ident(&self.config);
            if let Some((id, _)) = self.found.get(&name) {
                assert_eq!(
                    *id,
                    TypeId::of::<T::WithoutGenerics>(),
                    "two types are named {name}"
                );
                return;
            }
            let place = (TypeId::of::<T::WithoutGenerics>(), String::new());
            self.found.insert(name.clone(), place);
            let docs = T::docs().unwrap_or_default();
            let text = format!("{docs}export {}\n", T::decl(&self.config));
            if let Some((_, declaration)) = self.found.get_mut(&name) {
                *declaration = text;
            }
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

/// The content of `app/src/engine/api.ts`.
pub fn bindings() -> String {
    let mut types = Types::new();
    types.visit::<ApiError>();
    types.visit::<Envelope>();
    let mut methods = BTreeMap::new();
    for route in domain::routes() {
        let signature = (route.describe)(&mut types);
        let old = methods.insert(route.method, signature);
        assert!(old.is_none(), "two methods are named {}", route.method);
    }
    let mut out = HEADER.to_owned();
    for (_, text) in types.found.values() {
        let _ = write!(out, "\n{text}");
    }
    out.push_str("\n/** Parameters and result of each method. */\nexport interface Api {\n");
    for (method, Signature { params, result }) in methods {
        let _ = writeln!(
            out,
            "  '{method}': {{ params: {params}; result: {result} }};"
        );
    }
    out.push_str("}\n");
    out
}
