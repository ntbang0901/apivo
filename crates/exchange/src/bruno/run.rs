//! `bru.runRequest('Folder/Tên')` chỉ request theo đường dẫn, còn `pm.execution.runRequest` nhận ID hay
//! tên.

use s1post_store::{Doc, Tree};

use crate::{Bundle, foreign};

const CALL: &str = "pm.execution.runRequest(";

pub(super) fn link(tree: &mut Tree, bundle: &mut Bundle) {
    let mut requests = vec![];
    collect(tree, "", &mut requests);
    foreign::each_doc(tree, &mut |at, doc| {
        foreign::each_script(doc, &mut |script| {
            let mut from = 0;
            while let Some(found) = script[from..].find(CALL) {
                let open = from + found + CALL.len();
                from = open;
                let Some((path, length)) = literal(&script[open..]) else {
                    continue;
                };
                match find(&requests, &path) {
                    Some(id) => script.replace_range(open..open + length, &foreign::quote(id)),
                    None => bundle.note(
                        at,
                        format!("script chạy request `{path}` mà collection không có, hãy sửa tay"),
                    ),
                }
            }
        });
    });
}

/// Đường dẫn tên và ID của mọi request.
fn collect(tree: &Tree, at: &str, found: &mut Vec<(String, String)>) {
    for child in &tree.children {
        let name = child.doc.name();
        let path = match at {
            "" => name.to_owned(),
            at => format!("{at}/{name}"),
        };
        if matches!(child.doc.as_ref(), Doc::Request(_)) {
            found.push((path, child.id.clone()));
        } else {
            collect(child, &path, found);
        }
    }
}

/// Chuỗi trong nháy đứng ở đầu `text` và số byte nó chiếm.
fn literal(text: &str) -> Option<(String, usize)> {
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let end = text[1..].find([quote, '\n'])?;
    text[1 + end..]
        .starts_with(quote)
        .then(|| (text[1..1 + end].to_owned(), end + 2))
}

/// Tên file có thể khác tên request, nên chịu cả tên cuối đường dẫn khi chỉ một request mang tên đó.
fn find<'a>(requests: &'a [(String, String)], path: &str) -> Option<&'a str> {
    let path = path.trim_end_matches(".bru").trim_end_matches(".yml");
    if let Some((_, id)) = requests.iter().find(|(known, _)| known == path) {
        return Some(id);
    }
    let last = path.rsplit('/').next().unwrap_or(path);
    let mut named = requests
        .iter()
        .filter(|(known, _)| known.rsplit('/').next() == Some(last));
    match (named.next(), named.next()) {
        (Some((_, id)), None) => Some(id),
        _ => None,
    }
}
