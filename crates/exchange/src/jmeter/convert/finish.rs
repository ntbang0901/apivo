//! Gộp biến, cách chạy gợi ý và ghi chú thành kết quả nhập.

use std::sync::Arc;

use s1post_store::{CollectionDoc, Doc, Tree};

use super::Converter;
use crate::{
    Bundle,
    jmeter::functions,
    legacy::{clash::avoid_environments, report, secrets},
};

impl Converter<'_> {
    pub(super) fn finish(
        mut self,
        id: String,
        name: &str,
        description: String,
        children: Vec<Tree>,
    ) -> Bundle {
        functions::declare_properties(&mut self.found, &mut self.variables);
        for run in &mut self.runs {
            run.items.retain(|item| *item != id);
        }
        // Cách chạy gợi ý dùng file dữ liệu của chính nhóm đó, hoặc file đặt ở Test Plan.
        let data: Vec<(Vec<String>, String)> = self
            .runs
            .iter()
            .filter(|run| !run.data.is_empty())
            .map(|run| (run.items.clone(), run.data.clone()))
            .collect();
        for run in self.runs.iter_mut().filter(|run| run.data.is_empty()) {
            let own = data.iter().find(|(items, _)| *items == run.items);
            let shared = data.iter().find(|(items, _)| items.is_empty());
            if let Some((_, path)) = own.or(shared) {
                run.data.clone_from(path);
            }
        }
        self.fit_runs_to_data();
        let mut variables = std::mem::take(&mut self.addresses.variables);
        variables.retain(|one| !self.variables.has(&one.name));
        variables.append(&mut self.variables.list.clone());
        let mut collection = Tree {
            id,
            doc: Arc::new(Doc::Collection(CollectionDoc {
                name: name.to_owned(),
                description: description.trim().to_owned(),
                variables,
                runs: self.runs,
                ..CollectionDoc::default()
            })),
            children,
        };
        let mut files = self.files;
        secrets::sweep(&mut collection, &mut files, &self.variables);
        let mut bundle = Bundle {
            collections: vec![collection],
            files,
            ..Bundle::default()
        };
        avoid_environments(&mut bundle, &mut self.variables, self.beside);
        if self.disabled > 0 {
            bundle.note(
                "",
                format!("{} phần tử đang tắt được bỏ qua", self.disabled),
            );
        }
        for (place, text) in self.notes {
            bundle.note(place, text);
        }
        for text in self.found.notes {
            bundle.note("", text);
        }
        report::add(&mut bundle, &self.variables);
        bundle
    }
}
