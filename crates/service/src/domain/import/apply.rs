//! Đặt những gì đã đọc vào workspace theo lựa chọn của người dùng.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use s1post_exchange::{Bundle, ENVIRONMENT_ID, Note};
use s1post_local::EnvFile;
use s1post_store::{
    AuthDoc, CollectionDoc, Doc, EnvironmentDoc, FolderDoc, GLOBALS, Kind, Place, RequestDoc, Tree,
    VariableDoc, new_id,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    ImportId,
    env_file::{self, EnvValue, Snapshot},
    journal::{self, Desk, Done, doc_mut},
    note::Places,
    plan::{Plan, Row},
    view::{globals, old_id, same_collection, same_environment},
};
use crate::{ApiError, ctx::Ctx, domain::item::copy_name};

#[derive(Deserialize, TS)]
pub(super) struct ApplyImport {
    id: String,
    choices: Vec<FileChoice>,
}

/// Nhập gì từ một file, và đặt vào đâu. File không có mặt trong danh sách thì không được nhập.
#[derive(Deserialize, TS)]
#[serde(default)]
#[ts(optional_fields)]
#[derive(Default)]
struct FileChoice {
    file: String,
    /// Theo thứ tự collection trong bản kế hoạch.
    collections: Vec<Take>,
    environments: Vec<Take>,
    requests: bool,
    globals: TakeGlobals,
    /// Collection hay folder chứa những gì được nhập. Collection đặt vào đây thành một folder.
    place: Option<String>,
    /// Tên collection mới để chứa request lẻ, khi không chọn chỗ có sẵn.
    group: Option<String>,
    dotenv: Option<DotenvChoice>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum Take {
    #[default]
    Skip,
    /// Đặt cạnh bản đang có, nếu có.
    Add,
    Replace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
enum TakeGlobals {
    #[default]
    Skip,
    /// Chỉ thêm biến chưa có.
    Missing,
    Overwrite,
}

/// File `.env` sau khi người dùng đã xem và sửa.
#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct DotenvChoice {
    /// Tên environment mới, dùng khi không có `into`.
    name: String,
    into: Option<String>,
    variables: Vec<EnvValue>,
    watch: bool,
}

#[derive(Default, Serialize, TS)]
pub(super) struct ImportDone {
    /// Những gì vừa thêm hay thay, theo thứ tự trong bản kế hoạch.
    items: Vec<ImportedItem>,
    /// Số biến toàn cục đã thêm hoặc sửa.
    globals: usize,
    notes: Vec<DoneNote>,
}

#[derive(Serialize, TS)]
struct ImportedItem {
    id: String,
    kind: Kind,
    name: String,
}

#[derive(Serialize, TS)]
struct DoneNote {
    file: String,
    place: String,
    text: String,
    /// Phần tử được nhắc tới, khi biết chắc là cái nào.
    item: Option<String>,
}

pub(super) async fn apply(ctx: Ctx, params: ApplyImport) -> Result<ImportDone, ApiError> {
    let space = ctx.space()?.id.clone();
    let imports = ctx.app.imports();
    let plan = imports.take(&params.id, &space)?;
    match write(&ctx, plan.clone(), params.choices).await {
        Ok((done, steps)) => {
            imports.remember(params.id, steps);
            Ok(done)
        }
        Err(error) => {
            // Chưa ghi được gì thì người dùng còn sửa lựa chọn rồi bấm lại.
            imports.keep(params.id, plan);
            Err(error)
        }
    }
}

async fn write(
    ctx: &Ctx,
    plan: Arc<Plan>,
    choices: Vec<FileChoice>,
) -> Result<(ImportDone, Done), ApiError> {
    // Hỏi khóa mã hóa trước khi giữ workspace, vì hệ điều hành có thể hiện hộp thoại chờ người dùng.
    if needs_key(&plan, &choices) {
        ctx.app.key()?;
    }
    journal::run(ctx, move |desk| {
        let mut writer = Writer::new(desk);
        writer.write(&plan, &choices)?;
        Ok(writer.done)
    })
    .await
}

pub(super) async fn undo(ctx: Ctx, params: ImportId) -> Result<(), ApiError> {
    let imports = ctx.app.imports();
    let done = imports.take_done(&params.id, &ctx.space()?.id)?;
    journal::undo(&ctx, done).await.map_err(|(error, rest)| {
        if let Some(rest) = rest {
            imports.remember(params.id, rest);
        }
        error
    })
}

fn needs_key(plan: &Plan, choices: &[FileChoice]) -> bool {
    choices.iter().any(|choice| {
        let asked = choice
            .dotenv
            .as_ref()
            .is_some_and(|dotenv| dotenv.watch || dotenv.variables.iter().any(|one| one.secret));
        let row = plan.rows.iter().find(|row| row.id == choice.file);
        let bundle = row.and_then(|row| row.outcome.as_ref().ok());
        asked || bundle.is_some_and(has_secrets)
    })
}

fn has_secrets(bundle: &Bundle) -> bool {
    let is_secret = |variable: &VariableDoc| variable.secret;
    let in_collection = |tree: &Tree| match tree.doc.as_ref() {
        Doc::Collection(doc) => doc.variables.iter().any(is_secret),
        _ => false,
    };
    bundle.globals.iter().any(is_secret)
        || bundle
            .environments
            .iter()
            .any(|one| one.variables.iter().any(is_secret))
        || bundle.collections.iter().any(in_collection)
}

struct Writer<'d, 'a> {
    desk: &'d mut Desk<'a>,
    done: ImportDone,
    /// ID mới của các environment vừa nhập, theo ID cũ và theo tên trong từng file.
    environments: HashMap<String, String>,
    landed: Vec<Landed>,
    /// File đang được nhập, `None` khi là collection gom request của nhiều file.
    job: Option<usize>,
}

/// Một phần tử đã nằm trong workspace, và tên của nó lúc còn trong file.
struct Landed {
    id: String,
    name: String,
    job: Option<usize>,
}

type Job<'p> = (&'p Row, &'p Bundle, &'p FileChoice);

impl<'d, 'a> Writer<'d, 'a> {
    fn new(desk: &'d mut Desk<'a>) -> Self {
        Self {
            desk,
            done: ImportDone::default(),
            environments: HashMap::new(),
            landed: vec![],
            job: None,
        }
    }

    fn write(&mut self, plan: &Plan, choices: &[FileChoice]) -> Result<(), ApiError> {
        let mut jobs: Vec<Job> = vec![];
        for choice in choices {
            let row = plan.rows.iter().find(|row| row.id == choice.file);
            let row = row.ok_or_else(|| ApiError::invalid("file này không còn trong lần nhập"))?;
            let bundle = row.outcome.as_ref();
            let bundle =
                bundle.map_err(|error| ApiError::refused(format!("{}: {error}", row.name)))?;
            jobs.push((row, bundle, choice));
        }
        // Collection nhắc tới environment, kể cả environment nằm ở file khác, nên environment vào trước.
        self.environments(&jobs)?;
        let mut groups: BTreeMap<&str, Vec<&RequestDoc>> = BTreeMap::new();
        for (job, (row, bundle, choice)) in jobs.iter().enumerate() {
            self.job = Some(job);
            for (tree, take) in bundle.collections.iter().zip(&choice.collections) {
                self.collection(tree, *take, choice.place.as_deref(), &row.name)?;
            }
            if choice.requests {
                match (&choice.place, &choice.group) {
                    (Some(place), _) => self.requests(&bundle.requests, place)?,
                    (None, Some(name)) => groups
                        .entry(name.trim())
                        .or_default()
                        .extend(&bundle.requests),
                    (None, None) => {
                        return Err(ApiError::invalid("chưa chọn nơi chứa các request"));
                    }
                }
            }
            self.globals(&bundle.globals, choice.globals)?;
            if let Some(dotenv) = &choice.dotenv {
                self.dotenv(row, bundle, dotenv)?;
            }
        }
        self.job = None;
        for (name, requests) in groups {
            self.group(name, requests)?;
        }
        for (job, (row, bundle, _)) in jobs.iter().enumerate() {
            self.notes(job, &row.name, &bundle.notes);
        }
        Ok(())
    }

    fn environments(&mut self, jobs: &[Job]) -> Result<(), ApiError> {
        struct Planned<'p> {
            id: String,
            old: Option<String>,
            doc: &'p EnvironmentDoc,
            take: Take,
            job: usize,
        }
        let mut used = HashSet::new();
        let mut planned: Vec<Planned> = vec![];
        for (job, (row, bundle, choice)) in jobs.iter().enumerate() {
            if row.is_dotenv() {
                continue;
            }
            for (doc, take) in bundle.environments.iter().zip(&choice.environments) {
                if *take == Take::Skip {
                    continue;
                }
                let old = same_environment(doc, self.desk.files).filter(|id| !used.contains(id));
                let free = |id: &&str| self.desk.files.get(id).is_err() && !used.contains(*id);
                let id = match &old {
                    Some(id) if *take == Take::Replace => id.clone(),
                    _ => old_id(doc).filter(free).map_or_else(new_id, str::to_owned),
                };
                used.insert(id.clone());
                if let Some(old) = old_id(doc) {
                    self.environments.insert(old.to_owned(), id.clone());
                }
                planned.push(Planned {
                    id,
                    old,
                    doc,
                    take: *take,
                    job,
                });
            }
        }
        let by_name: HashMap<(usize, &str), &str> = planned
            .iter()
            .map(|one| ((one.job, one.doc.name.as_str()), one.id.as_str()))
            .collect();
        for one in &planned {
            self.job = Some(one.job);
            let mut doc = one.doc.clone();
            doc.extra.remove(ENVIRONMENT_ID);
            doc.extends = doc.extends.and_then(|base| {
                let named = by_name
                    .get(&(one.job, base.as_str()))
                    .map(|id| (*id).to_owned());
                self.environment_id(&base).or(named)
            });
            self.environment(&one.id, one.old.as_deref(), doc, one.take)?;
        }
        Ok(())
    }

    fn environment_id(&self, id: &str) -> Option<String> {
        let imported = self.environments.get(id).cloned();
        imported.or_else(|| {
            self.desk
                .files
                .environments()
                .iter()
                .find(|known| *known == id)
                .cloned()
        })
    }

    fn environment(
        &mut self,
        id: &str,
        old: Option<&str>,
        mut doc: EnvironmentDoc,
        take: Take,
    ) -> Result<(), ApiError> {
        let name = doc.name.clone();
        let secrets = take_secrets(&mut doc.variables);
        let known = old
            .map(|old| self.desk.files.get(old))
            .transpose()?
            .map(|entry| entry.doc.clone());
        let id = match (take, old, known.as_deref()) {
            (Take::Replace, Some(old), Some(Doc::Environment(known))) => {
                // App khác không có những thứ này, nên thiếu trong file không có nghĩa là muốn bỏ.
                let kept =
                    |new: String, old: &str| if new.is_empty() { old.to_owned() } else { new };
                doc.color = kept(doc.color, &known.color);
                doc.description = kept(doc.description, &known.description);
                doc.extends = doc.extends.or_else(|| known.extends.clone());
                self.desk
                    .replace(old, &with_id(id, Doc::Environment(doc)))?
            }
            _ => {
                self.name_copy(&mut doc.name, old)?;
                self.desk
                    .insert(&with_id(id, Doc::Environment(doc)), &Place::default())?
            }
        };
        self.fill_secrets(&id, secrets)?;
        self.imported(&id, &name)
    }

    /// Bản sao cùng tên với bản đang có thì thêm "(bản sao)" để còn phân biệt được.
    fn name_copy(&self, name: &mut String, old: Option<&str>) -> Result<(), ApiError> {
        if let Some(old) = old
            && self.desk.files.get(old)?.doc.name() == name
        {
            *name = copy_name(self.desk.files, old)?;
        }
        Ok(())
    }

    fn collection(
        &mut self,
        tree: &Tree,
        take: Take,
        place: Option<&str>,
        file: &str,
    ) -> Result<(), ApiError> {
        if take == Take::Skip {
            return Ok(());
        }
        let name = tree.doc.name();
        let mut tree = tree.clone();
        let Doc::Collection(doc) = doc_mut(&mut tree) else {
            return Err(ApiError::internal("bản nhập không phải collection"));
        };
        let secrets = take_secrets(&mut doc.variables);
        doc.environments = doc
            .environments
            .iter()
            .filter_map(|id| self.environment_id(id))
            .collect();
        if let Some(place) = place {
            let doc = doc.clone();
            return self.folder(&tree, doc, secrets, place, file);
        }
        let old = same_collection(&tree, self.desk.files);
        let id = match old {
            Some(old) if take == Take::Replace => self.desk.replace(&old, &tree)?,
            old => {
                let mut copy = name.to_owned();
                self.name_copy(&mut copy, old.as_deref())?;
                doc_mut(&mut tree).set_name(copy);
                let tree = if old.is_some() {
                    tree.with_new_ids()
                } else {
                    tree
                };
                self.desk.insert(&tree, &Place::default())?
            }
        };
        self.fill_secrets(&id, secrets)?;
        self.imported(&id, name)
    }

    /// Cả một collection thành một folder trong `place`. Folder không có biến, nên biến của nó chuyển
    /// lên collection ngoài cùng.
    fn folder(
        &mut self,
        tree: &Tree,
        doc: CollectionDoc,
        secrets: Vec<(String, Value)>,
        place: &str,
        file: &str,
    ) -> Result<(), ApiError> {
        let root = self
            .desk
            .files
            .lineage(place)
            .last()
            .map(|entry| entry.id.clone());
        let root =
            root.ok_or_else(|| ApiError::not_found("nơi đã chọn không còn trong workspace"))?;
        let mut variables = self.desk.variables(&root)?;
        let known: HashSet<String> = variables.iter().map(|one| one.name.clone()).collect();
        let (taken, fresh): (Vec<_>, Vec<_>) = doc
            .variables
            .into_iter()
            .partition(|one| known.contains(&one.name));
        variables.extend(fresh);
        self.desk.set_variables(&root, variables)?;
        let fresh = secrets
            .into_iter()
            .filter(|(name, _)| !known.contains(name));
        self.fill_secrets(&root, fresh.collect())?;
        for one in taken {
            self.done.notes.push(DoneNote {
                file: file.to_owned(),
                place: one.name,
                text: "collection chứa nó đã có biến này nên giá trị đang có được giữ nguyên"
                    .into(),
                item: Some(root.clone()),
            });
        }
        let folder = FolderDoc {
            name: doc.name,
            description: doc.description,
            tags: doc.tags,
            headers: doc.headers,
            // Ở collection, không ghi gì là không xác thực; ở folder thì lại là lấy của cấp trên.
            auth: doc.auth.or_else(|| {
                Some(AuthDoc {
                    kind: "none".into(),
                    ..AuthDoc::default()
                })
            }),
            scripts: doc.scripts,
            settings: doc.settings,
            extra: doc.extra,
        };
        let tree = Tree {
            id: new_id(),
            doc: Arc::new(Doc::Folder(folder)),
            children: tree.children.clone(),
        };
        let id = self.desk.insert(&tree, &inside(place))?;
        self.imported(&id, tree.doc.name())
    }

    fn requests(&mut self, requests: &[RequestDoc], place: &str) -> Result<(), ApiError> {
        for doc in requests {
            let id = self.desk.insert(
                &Tree::leaf(Doc::Request(Box::new(doc.clone()))),
                &inside(place),
            )?;
            self.imported(&id, &doc.name)?;
        }
        Ok(())
    }

    fn group(&mut self, name: &str, requests: Vec<&RequestDoc>) -> Result<(), ApiError> {
        if name.is_empty() {
            return Err(ApiError::invalid("collection mới phải có tên"));
        }
        let leaf = |doc: &RequestDoc| Tree::leaf(Doc::Request(Box::new(doc.clone())));
        let tree = Tree {
            children: requests.into_iter().map(leaf).collect(),
            ..Tree::leaf(Doc::Collection(CollectionDoc {
                name: name.to_owned(),
                ..CollectionDoc::default()
            }))
        };
        let id = self.desk.insert(&tree, &Place::default())?;
        self.imported(&id, name)
    }

    fn globals(&mut self, incoming: &[VariableDoc], take: TakeGlobals) -> Result<(), ApiError> {
        if take == TakeGlobals::Skip || incoming.is_empty() {
            return Ok(());
        }
        let mut incoming = incoming.to_vec();
        let mut known = globals(self.desk.files);
        if take == TakeGlobals::Missing {
            incoming.retain(|one| known.iter().all(|known| known.name != one.name));
        }
        let secrets = take_secrets(&mut incoming);
        self.done.globals += incoming.len();
        for one in incoming {
            match known.iter_mut().find(|known| known.name == one.name) {
                Some(known) => {
                    // Giá trị riêng thắng giá trị trong file, nên để lại thì giá trị mới không được dùng.
                    self.desk.forget_value(GLOBALS, &one.name)?;
                    *known = one;
                }
                None => known.push(one),
            }
        }
        self.desk.set_variables(GLOBALS, known)?;
        self.fill_secrets(GLOBALS, secrets)
    }

    fn dotenv(
        &mut self,
        row: &Row,
        bundle: &Bundle,
        choice: &DotenvChoice,
    ) -> Result<(), ApiError> {
        let id = match &choice.into {
            Some(id) => id.clone(),
            None => {
                let name = choice.name.trim();
                if name.is_empty() {
                    return Err(ApiError::invalid("môi trường phải có tên"));
                }
                let doc = EnvironmentDoc {
                    name: name.to_owned(),
                    ..EnvironmentDoc::default()
                };
                self.desk
                    .insert(&Tree::leaf(Doc::Environment(doc)), &Place::default())?
            }
        };
        env_file::fill(self.desk, &id, &choice.variables)?;
        if choice.watch {
            let path = row.disk_path();
            let path =
                path.ok_or_else(|| ApiError::refused("chỉ theo dõi được file chọn từ máy này"))?;
            let seen = bundle.environments.first();
            let snapshot = Snapshot::new(seen.map_or(&[], |one| &one.variables));
            self.desk.watch(
                EnvFile {
                    environment: id.clone(),
                    path: path.display().to_string(),
                    // File có thể đã đổi từ lúc xem trước. Để trống thì lần xem đầu tiên sẽ so nội dung.
                    stamp: String::new(),
                },
                &snapshot,
            )?;
        }
        self.imported(&id, &choice.name)
    }

    fn fill_secrets(&mut self, scope: &str, secrets: Vec<(String, Value)>) -> Result<(), ApiError> {
        for (name, value) in secrets {
            self.desk.set_value(scope, &name, &value, true)?;
        }
        Ok(())
    }

    /// `name` là tên trong file, có thể khác tên trong workspace khi là bản sao.
    fn imported(&mut self, id: &str, name: &str) -> Result<(), ApiError> {
        let entry = self.desk.files.get(id)?;
        self.landed.push(Landed {
            id: id.to_owned(),
            name: name.to_owned(),
            job: self.job,
        });
        self.done.items.push(ImportedItem {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.doc.name().to_owned(),
        });
        Ok(())
    }

    fn notes(&mut self, job: usize, file: &str, notes: &[Note]) {
        if notes.is_empty() {
            return;
        }
        let is_mine = |one: &&Landed| one.job.is_none_or(|from| from == job);
        let landed: Vec<&Landed> = self.landed.iter().filter(is_mine).collect();
        let mut places = Places::default();
        for one in &landed {
            places.add(&one.id, &one.name, self.desk.files);
        }
        // Lời chú có thể nói về một biến, thứ chỉ thấy được khi mở phần tử chứa nó.
        let only = match landed[..] {
            [one] => Some(&one.id),
            _ => None,
        };
        self.done.notes.extend(notes.iter().map(|note| {
            DoneNote {
                file: file.to_owned(),
                place: note.place.clone(),
                text: note.text.clone(),
                item: places
                    .find(&note.place)
                    .or_else(|| only.filter(|_| !note.place.is_empty()).cloned()),
            }
        }));
    }
}

fn inside(parent: &str) -> Place {
    Place {
        parent: Some(parent.to_owned()),
        index: None,
    }
}

fn with_id(id: &str, doc: Doc) -> Tree {
    Tree {
        id: id.to_owned(),
        ..Tree::leaf(doc)
    }
}

/// Lấy giá trị bí mật ra khỏi biến trước khi biến được ghi vào file. Giá trị trống nghĩa là app cũ
/// không xuất nó ra, nên không được đè lên giá trị đang có.
fn take_secrets(variables: &mut [VariableDoc]) -> Vec<(String, Value)> {
    let secrets = variables.iter_mut().filter(|variable| variable.secret);
    let mut found: Vec<(bool, String, Value)> = secrets
        .filter_map(|variable| {
            Some((
                variable.enabled,
                variable.name.clone(),
                variable.value.take()?,
            ))
        })
        .filter(|(_, _, value)| !value.is_null() && value != "")
        .collect();
    // Hai biến cùng tên thì biến đang bật mới là giá trị được dùng.
    found.sort_by_key(|(enabled, _, _)| *enabled);
    found
        .into_iter()
        .map(|(_, name, value)| (name, value))
        .collect()
}
