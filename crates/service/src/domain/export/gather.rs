//! Gom những phần tử được chọn thành thứ để ghi ra, với đúng những giá trị được phép ra file.

mod values;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use s1post_exchange::write::{Environment, Export, Omission};
use s1post_store::{Doc, GLOBALS, Kind, StoreError, Tree, Workspace, id_from};

use super::{Selection, plain, plain::PlainSecret};
use crate::{ApiError, ctx::Ctx};
use values::Values;

pub(super) struct Gathered {
    pub export: Export,
    /// Tên của thứ đang xuất, để đặt tên file.
    pub title: String,
    pub secrets: Vec<String>,
    pub local_values: u32,
    pub plain: Vec<PlainSecret>,
    /// File hỏng trong những gì được chọn.
    pub unreadable: Vec<Omission>,
    pub unsaved: Vec<String>,
    paths: HashMap<String, String>,
    /// Collection chỉ xuất một phần: ID trong file, rồi ID thật trong cây.
    renamed: HashMap<String, String>,
}

impl Gathered {
    pub fn path_of(&self, id: &str) -> String {
        self.paths.get(id).cloned().unwrap_or_default()
    }

    /// ID trong cây của một phần tử trong file.
    pub fn original<'a>(&'a self, id: &'a str) -> &'a str {
        self.renamed.get(id).map_or(id, String::as_str)
    }
}

pub(super) async fn gather(ctx: &Ctx, selection: Selection) -> Result<Gathered, ApiError> {
    let items = selection.items.clone();
    let drafts = ctx.db().drafts(&ctx.space()?.id)?;
    let picked = ctx
        .files(move |files| Picked::read(files, items.as_deref()))
        .await?;
    let secrets = selection.secrets == Some(true);
    let local = selection.local_values == Some(true);
    ctx.blocking(move |ctx| {
        let Picked {
            mut export,
            title,
            paths,
            unreadable,
        } = picked;
        let mut values = Values::new(ctx, secrets, local);
        let mut unsaved = vec![];
        let ids = paths.keys();
        for id in ids.filter(|id| drafts.contains_key(*id)) {
            unsaved.push(paths[id].clone());
        }
        unsaved.sort();
        let mut renamed = HashMap::new();
        for (tree, layer) in export.collections.iter_mut().zip(&title.layers) {
            if tree.id != *layer {
                renamed.insert(tree.id.clone(), layer.clone());
            }
            if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
                values.apply(layer, &mut doc.variables)?;
            }
        }
        for environment in &mut export.environments {
            values.apply(&environment.id, &mut environment.doc.variables)?;
        }
        if let Some(globals) = &mut export.globals {
            values.apply(GLOBALS, &mut globals.variables)?;
        }
        let mut gathered = Gathered {
            export,
            title: title.name,
            secrets: values.secrets,
            local_values: values.local_values,
            plain: vec![],
            unreadable,
            unsaved,
            paths,
            renamed,
        };
        gathered.plain = plain::find(&gathered, &values.known);
        Ok(gathered)
    })
    .await
}

struct Title {
    name: String,
    /// ID gốc của các collection, theo thứ tự trong `Export`. Giá trị biến được cất theo ID này, còn
    /// collection chỉ xuất một phần thì mang ID khác.
    layers: Vec<String>,
}

/// Những gì đọc từ file, trước khi ghép giá trị của máy này.
struct Picked {
    export: Export,
    title: Title,
    paths: HashMap<String, String>,
    unreadable: Vec<Omission>,
}

impl Picked {
    fn read(files: &Workspace, items: Option<&[String]>) -> Result<Self, StoreError> {
        let every;
        let items = match items {
            Some(items) => items,
            None => {
                let ids = files.collections().iter().chain(files.environments());
                every = ids.cloned().chain([GLOBALS.to_owned()]).collect::<Vec<_>>();
                &every
            }
        };
        let mut wanted: HashSet<&str> = HashSet::new();
        // Theo thứ tự trong cây chứ không theo thứ tự bấm chọn, để xuất lại ra y như cũ.
        let mut roots = BTreeMap::new();
        let mut chosen = vec![];
        let mut wants_globals = false;
        for id in items {
            if id == GLOBALS {
                wants_globals = true;
                continue;
            }
            let entry = files.get(id)?;
            if entry.kind == Kind::Environment {
                chosen.push(entry.id.clone());
                continue;
            }
            let root = files.lineage(id).last().map_or(id.as_str(), |top| &top.id);
            let at = files.collections().iter().position(|one| one == root);
            roots.insert(at.unwrap_or(usize::MAX), root.to_owned());
            wanted.insert(&entry.id);
        }
        chosen.sort_by_key(|id| files.environments().iter().position(|one| one == id));
        chosen.dedup();

        let mut paths = HashMap::new();
        let mut unreadable = vec![];
        let mut export = Export {
            workspace: files.manifest().name.clone(),
            ..Export::default()
        };
        let mut layers = vec![];
        let mut names = vec![];
        for root in roots.values() {
            let whole = files.tree(root)?;
            let Some(mut tree) = prune(&whole, &wanted) else {
                continue;
            };
            let name = whole.doc.name().to_owned();
            walk(files, root, "", &wanted, false, &mut paths, &mut unreadable);
            if wanted.contains(root.as_str()) {
                names.push(name);
            } else {
                names.push(narrow(&mut tree, files, &wanted));
            }
            layers.push(root.clone());
            export.collections.push(tree);
        }
        for id in &chosen {
            let mut next = Some(id.clone());
            let mut is_chosen = true;
            while let Some(id) = next.take() {
                if export.environments.iter().any(|one| one.id == id) {
                    break;
                }
                let Ok(entry) = files.get(&id) else {
                    break;
                };
                let Doc::Environment(doc) = entry.doc.as_ref() else {
                    break;
                };
                paths.insert(id.clone(), doc.name.clone());
                if let Some(problem) = &entry.problem {
                    unreadable.push(broken(&id, &entry.path.display(), &problem.message));
                    break;
                }
                if is_chosen {
                    names.push(doc.name.clone());
                }
                next = doc.extends.clone();
                export.environments.push(Environment {
                    id,
                    doc: doc.clone(),
                    chosen: is_chosen || chosen.contains(&entry.id),
                });
                is_chosen = false;
            }
        }
        if wants_globals
            && let Ok(entry) = files.get(GLOBALS)
            && let Doc::Environment(doc) = entry.doc.as_ref()
        {
            paths.insert(GLOBALS.into(), doc.name.clone());
            export.globals = Some(doc.clone());
        }
        let name = match names.as_slice() {
            [only] => only.clone(),
            _ => export.workspace.clone(),
        };
        Ok(Self {
            export,
            title: Title { name, layers },
            paths,
            unreadable,
        })
    }
}

/// Giữ những phần tử được chọn cùng đường đi tới chúng, vì biến, xác thực và script nằm trên đường
/// đó.
fn prune(tree: &Tree, wanted: &HashSet<&str>) -> Option<Tree> {
    if wanted.contains(tree.id.as_str()) {
        return Some(tree.clone());
    }
    let children: Vec<Tree> = tree
        .children
        .iter()
        .filter_map(|child| prune(child, wanted))
        .collect();
    (!children.is_empty()).then(|| Tree {
        id: tree.id.clone(),
        doc: tree.doc.clone(),
        children,
    })
}

/// Collection chỉ xuất một phần thì mang ID riêng, để nhập lại không đè lên bản đầy đủ. Trả về tên
/// của nó.
fn narrow(tree: &mut Tree, files: &Workspace, wanted: &HashSet<&str>) -> String {
    let mut inside: Vec<&str> = wanted
        .iter()
        .filter(|id| files.lineage(id).iter().any(|one| one.id == tree.id))
        .copied()
        .collect();
    inside.sort_unstable();
    let mut name = tree.doc.name().to_owned();
    if let [only] = inside.as_slice()
        && let Ok(entry) = files.get(only)
    {
        name = format!("{name} - {}", entry.doc.name());
    }
    tree.id = id_from(&format!("{} {}", tree.id, inside.join(" ")));
    Arc::make_mut(&mut tree.doc).set_name(name.clone());
    name
}

/// Ghi đường đi tới từng phần tử được xuất, và nêu những file hỏng nằm trong đó.
fn walk(
    files: &Workspace,
    id: &str,
    above: &str,
    wanted: &HashSet<&str>,
    is_inside: bool,
    paths: &mut HashMap<String, String>,
    unreadable: &mut Vec<Omission>,
) {
    let Ok(entry) = files.get(id) else {
        return;
    };
    let name = match above {
        "" => entry.doc.name().to_owned(),
        above => format!("{above} / {}", entry.doc.name()),
    };
    let is_inside = is_inside || wanted.contains(id);
    let is_taken = is_inside
        || wanted
            .iter()
            .any(|one| files.lineage(one).iter().any(|line| line.id == id));
    // File hỏng không đọc được tên nên chỉ biết là nằm trong phần tử đang xuất.
    if !is_taken && entry.problem.is_none() {
        return;
    }
    if let Some(problem) = &entry.problem {
        if is_inside {
            paths.insert(id.to_owned(), name);
            unreadable.push(broken(id, &entry.path.display(), &problem.message));
        }
        return;
    }
    paths.insert(id.to_owned(), name.clone());
    for child in &entry.children {
        walk(files, child, &name, wanted, is_inside, paths, unreadable);
    }
}

fn broken(id: &str, path: &impl std::fmt::Display, why: &str) -> Omission {
    Omission {
        item: id.to_owned(),
        text: format!("file đang có lỗi nên không nằm trong file xuất: {path} ({why})"),
    }
}
