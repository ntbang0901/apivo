use s1post_store::{EnvironmentDoc, VariableDoc};

use super::{Environment, Export};

/// Môi trường được chọn, đã gộp đủ biến lấy từ những môi trường nó kế thừa. Trả kèm tên môi trường
/// mà nó lấy biến trực tiếp.
pub(super) fn flattened(export: &Export) -> Vec<(&Environment, EnvironmentDoc, Option<&str>)> {
    let find = |id: &str| export.environments.iter().find(|one| one.id == id);
    let chosen = export.environments.iter().filter(|one| one.chosen);
    chosen
        .map(|environment| {
            let mut chain = vec![environment];
            while let Some(base) = chain[chain.len() - 1].doc.extends.as_deref().and_then(find)
                // Hai môi trường trỏ vào nhau thì dừng ở vòng đầu.
                && chain.iter().all(|one| one.id != base.id)
            {
                chain.push(base);
            }
            let mut variables: Vec<VariableDoc> = vec![];
            for variable in chain.iter().rev().flat_map(|one| &one.doc.variables) {
                match variables.iter_mut().find(|old| old.name == variable.name) {
                    // Biến đang tắt không che biến của môi trường gốc.
                    Some(old) if variable.enabled => *old = variable.clone(),
                    Some(_) => {}
                    None => variables.push(variable.clone()),
                }
            }
            let doc = EnvironmentDoc {
                variables,
                extends: None,
                ..environment.doc.clone()
            };
            let base = chain.get(1).map(|one| one.doc.name.as_str());
            (environment, doc, base)
        })
        .collect()
}
