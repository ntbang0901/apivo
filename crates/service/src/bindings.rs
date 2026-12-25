//! Sinh kiểu TypeScript từ chính kiểu của Rust, để hai bên không thể lệch nhau.

use std::{
    any::TypeId,
    collections::{BTreeMap, HashSet},
    fmt::Write,
};

use ts_rs::{Config, TS, TypeVisitor};

use crate::{ApiError, Envelope, domain};

const HEADER: &str = "// Sinh tự động từ crates/service. Đừng sửa tay: chạy `pnpm bindings`.\n";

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
            // Thời gian và số byte đều nhỏ hơn 2^53 nên số thường của JavaScript là đủ.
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
        // Cây và JSON tự chứa chính nó.
        if !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        // Chỉ kiểu tự khai báo mới có nơi xuất riêng; `Vec` hay `Option` thì chỉ cần kiểu bên trong.
        if T::output_path().is_some() {
            let name = T::ident(&self.config);
            if let Some((id, _)) = self.found.get(&name) {
                assert_eq!(
                    *id,
                    TypeId::of::<T::WithoutGenerics>(),
                    "hai kiểu cùng tên {name}"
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

/// Nội dung file `app/src/engine/api.ts`.
pub fn bindings() -> String {
    let mut types = Types::new();
    types.visit::<ApiError>();
    types.visit::<Envelope>();
    let mut methods = BTreeMap::new();
    for route in domain::routes() {
        let signature = (route.describe)(&mut types);
        let old = methods.insert(route.method, signature);
        assert!(old.is_none(), "hai phương thức cùng tên {}", route.method);
    }
    let mut out = HEADER.to_owned();
    for (_, text) in types.found.values() {
        let _ = write!(out, "\n{text}");
    }
    out.push_str("\n/** Tham số và kết quả của từng phương thức. */\nexport interface Api {\n");
    for (method, Signature { params, result }) in methods {
        let _ = writeln!(
            out,
            "  '{method}': {{ params: {params}; result: {result} }};"
        );
    }
    out.push_str("}\n");
    out
}
