//! Chuyển và chép phần tử giữa hai workspace.

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use s1post_store::{
    CollectionDoc, Doc, Kind, Place, StoreError, Tree, Workspace, carry_mock_files,
    shared_mock_files,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Spot;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{grpc::carry, rename::EditedDoc, trash},
    route::Route,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.copyTo", copy_to),
        Route::new("item.moveTo", move_to),
        Route::new("item.undoTransfer", undo),
    ]
}

#[derive(Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct Transfer {
    ids: Vec<String>,
    /// Thư mục của workspace đang chứa chúng. Bỏ trống là workspace đang mở.
    from: Option<String>,
    /// Thư mục của workspace nhận. Bỏ trống là workspace đang mở.
    to: Option<String>,
    place: Spot,
    /// Tạo collection mang tên này ở nơi nhận rồi đặt vào đó, thay cho `place`.
    new_collection: Option<String>,
    /// Environment chép theo. Cái nào nơi nhận đã có thì để nguyên cái của nơi nhận. Bỏ trống là
    /// những environment mà các environment trong `ids` lấy biến từ đó.
    environments: Option<Vec<String>>,
    /// Những bản đang sửa ở workspace đang mở: bản chép lấy đúng chữ người dùng đang thấy. Chuyển
    /// thì không dùng, vì giao diện đã hỏi lưu trước.
    drafts: Option<Vec<EditedDoc>>,
}

/// Các biến không đi theo, hoặc đi theo mà không có giá trị.
#[derive(Clone, Serialize, TS)]
pub(super) struct LeftVariables {
    /// Tên collection hoặc environment chứa chúng.
    pub name: String,
    pub variables: Vec<String>,
}

#[derive(Serialize, TS)]
pub(crate) struct Transferred {
    /// ID ở nơi nhận, cùng thứ tự với `ids` đã gửi.
    pub ids: Vec<String>,
    /// Mọi thứ đã thêm vào nơi nhận, gồm cả environment.
    pub created: Vec<String>,
    /// ID trong thùng rác của những gì đã rời workspace cũ.
    pub trash: Vec<String>,
    /// Số bản liên kết ở lại, đã được tách ra thành request riêng.
    detached: usize,
    secrets: Vec<LeftVariables>,
    /// File định nghĩa gRPC và code dùng chung của mock vừa chép sang, để hoàn tác thì bỏ lại đúng chúng.
    pub files: Vec<String>,
    /// Những file như vậy mà nơi nhận đã có với nội dung khác, nên giữ bản ở đó.
    pub kept: Vec<String>,
}

async fn copy_to(ctx: Ctx, params: Transfer) -> Result<Transferred, ApiError> {
    let (source, target) = ends(&ctx, &params).await?;
    let mut load = pack(&source, &params).await?;
    // Workspace khác có thể có phần tử trùng ID với phần tử đang mở ở đây.
    if params.from.is_none() {
        let drafts = params.drafts.iter().flatten();
        let edited: BTreeMap<_, _> = drafts
            .map(|draft| (draft.id.clone(), draft.doc.clone()))
            .collect();
        load.items.iter_mut().for_each(|item| item.overlay(&edited));
    }
    load.items = Tree::with_new_ids(&load.items);
    deliver(&source, &target, load).await
}

/// Chuyển nguyên những phần tử này xuống cuối danh sách của workspace kia, không chép kèm gì thêm.
pub(crate) async fn move_whole(
    ctx: &Ctx,
    ids: Vec<String>,
    from: &str,
    to: &str,
) -> Result<Transferred, ApiError> {
    let params = Transfer {
        ids,
        from: Some(from.to_owned()),
        to: Some(to.to_owned()),
        place: Spot::default(),
        new_collection: None,
        environments: Some(vec![]),
        drafts: None,
    };
    move_to(ctx.clone(), params).await
}

async fn move_to(ctx: Ctx, params: Transfer) -> Result<Transferred, ApiError> {
    let (source, target) = ends(&ctx, &params).await?;
    if source.space()?.root == target.space()?.root {
        return Err(ApiError::invalid(
            "các phần tử này đang ở chính workspace đó",
        ));
    }
    let load = pack(&source, &params).await?;
    let ids: Vec<String> = load.old.clone();
    let mut done = deliver(&source, &target, load).await?;
    let folder = trash::folder(&source)?;
    let (thrown, failure) = source
        .files(move |files| Ok(trash::throw(files, &ids, &folder)))
        .await?;
    done.trash = trash::remember(&source, &thrown)?;
    done.detached = thrown.iter().map(|one| one.removed.detached).sum();
    if let Some(error) = failure {
        // Nơi cũ không bỏ ra được thì coi như chưa chuyển, để không thứ gì nằm ở hai nơi.
        take_back(&source, &target, &done.created, &done.trash).await?;
        let roots = (source.space()?.root.clone(), target.space()?.root.clone());
        carry::take_back(roots.0, roots.1, done.files).await?;
        return Err(error.into());
    }
    Ok(done)
}

async fn ends(ctx: &Ctx, params: &Transfer) -> Result<(Ctx, Ctx), ApiError> {
    Ok((
        ctx.at(params.from.clone()).await?,
        ctx.at(params.to.clone()).await?,
    ))
}

/// Những gì sắp rời khỏi một workspace.
struct Load {
    old: Vec<String>,
    items: Vec<Tree>,
    environments: Vec<Tree>,
    place: Place,
    new_collection: Option<String>,
    /// ID và thư mục của những mock trong `old`.
    mocks: Vec<(String, PathBuf)>,
    /// File trong `mocks/_lib` mà chúng cần, cùng nội dung.
    shared: Vec<(String, Vec<u8>)>,
}

async fn pack(source: &Ctx, params: &Transfer) -> Result<Load, ApiError> {
    let params = params.clone();
    source
        .files(move |files| {
            let wanted: HashSet<&String> = params.ids.iter().collect();
            // Chọn cả folder lẫn thứ bên trong thì thứ bên trong đi cùng folder.
            let is_outer = |id: &&String| {
                let line = files.lineage(id);
                !line.iter().skip(1).any(|entry| wanted.contains(&entry.id))
            };
            let old: Vec<String> = params.ids.iter().filter(is_outer).cloned().collect();
            old.iter().try_for_each(|id| all_readable(files, id))?;
            let items = trees(files, &old)?;
            let mut environments: Vec<String> = vec![];
            for id in params.environments.as_ref().unwrap_or(&old) {
                for id in environment_line(files, id) {
                    if !environments.contains(&id) && !old.contains(&id) {
                        environments.push(id);
                    }
                }
            }
            let mocks: Vec<(String, PathBuf)> = old
                .iter()
                .filter_map(|id| files.get(id).ok())
                .filter(|entry| entry.kind == Kind::Mock)
                .filter_map(|entry| Some((entry.id.clone(), entry.path.parent()?.to_owned())))
                .collect();
            Ok(Load {
                shared: shared_code(files.root(), &items, &mocks),
                mocks,
                items,
                environments: trees(files, &environments)?,
                old,
                place: params.place.into(),
                new_collection: params.new_collection,
            })
        })
        .await
}

/// Code của mock nào đó nhắc tới `_lib` thì cả thư mục đi theo, vì file trong đó gọi lẫn nhau.
fn shared_code(root: &Path, items: &[Tree], mocks: &[(String, PathBuf)]) -> Vec<(String, Vec<u8>)> {
    let uses_shared = |tree: &Tree| match tree.doc.as_ref() {
        Doc::Mock(doc) => {
            let own = doc.scenarios.iter().filter_map(|one| one.code.as_ref());
            let helpers = doc.helpers.iter().flatten().map(|one| &one.code);
            own.chain(helpers).any(|code| code.contains("_lib/"))
        }
        _ => false,
    };
    let Some((_, home)) = mocks.first().filter(|_| items.iter().any(uses_shared)) else {
        return vec![];
    };
    let read = |path: PathBuf| {
        let inside = path.strip_prefix(root).ok()?.iter();
        let inside: Vec<_> = inside.map(|part| part.to_string_lossy()).collect();
        Some((inside.join("/"), fs::read(&path).ok()?))
    };
    shared_mock_files(home)
        .into_iter()
        .filter_map(read)
        .collect()
}

/// File hỏng không chép được, và bỏ sót nó trong im lặng thì người dùng tưởng đã chuyển đủ.
fn all_readable(files: &Workspace, id: &str) -> Result<(), StoreError> {
    let entry = files.get(id)?;
    if entry.problem.is_some() {
        return Err(StoreError::Refused(format!(
            "file của “{}” đang có lỗi nên chưa chuyển được; hãy sửa file {} trước",
            entry.doc.name(),
            entry.path.display()
        )));
    }
    let mut children = entry.children.iter();
    children.try_for_each(|id| all_readable(files, id))
}

fn trees(files: &Workspace, ids: &[String]) -> Result<Vec<Tree>, StoreError> {
    ids.iter().map(|id| files.tree(id)).collect()
}

/// Environment và những environment nó lấy biến từ đó, cái gốc đứng đầu.
fn environment_line(files: &Workspace, id: &str) -> Vec<String> {
    let mut line = vec![];
    let mut next = Some(id.to_owned());
    while let Some(id) = next.take_if(|id| !line.contains(id)) {
        if let Ok(entry) = files.get(&id)
            && let Doc::Environment(doc) = entry.doc.as_ref()
        {
            line.push(id);
            next = doc.extends.clone();
        }
    }
    line.reverse();
    line
}

async fn deliver(source: &Ctx, target: &Ctx, mut load: Load) -> Result<Transferred, ApiError> {
    let bin = trash::folder(target)?.join("dang-chuyen");
    let spare = bin.clone();
    let definitions = carry::definitions_of(&load.items);
    let shared = std::mem::take(&mut load.shared);
    let added = target
        .files(move |files| {
            let mut added = Added::default();
            if let Err(error) = added.fill(files, load) {
                added.drop_all(files, &spare);
                return Err(error);
            }
            Ok(added)
        })
        .await?;
    let roots = (source.space()?.root.clone(), target.space()?.root.clone());
    let carried = async {
        let secrets = carry_values(source, target, &added.scopes).await?;
        let definitions = carry::carry(roots.0, roots.1, definitions, shared).await?;
        Ok::<_, ApiError>((secrets, definitions))
    };
    let (secrets, carried) = match carried.await {
        Ok(carried) => carried,
        Err(error) => {
            let undo = move |files: &mut Workspace| {
                added.drop_all(files, &bin);
                Ok(())
            };
            target.files(undo).await?;
            return Err(error);
        }
    };
    Ok(Transferred {
        ids: added.ids,
        created: added.created,
        trash: vec![],
        detached: 0,
        secrets,
        files: carried.files,
        kept: carried.kept,
    })
}

#[derive(Default)]
struct Added {
    ids: Vec<String>,
    created: Vec<String>,
    /// ID cũ và mới của những nơi có biến.
    scopes: Vec<(String, String)>,
}

impl Added {
    fn fill(&mut self, files: &mut Workspace, load: Load) -> Result<(), StoreError> {
        let mut place = load.place;
        let is_missing = |tree: &Tree| files.get(&tree.id).is_err();
        let missing: Vec<Tree> = load.environments.into_iter().filter(is_missing).collect();
        let ids = self.insert(files, &missing, &Place::default())?;
        let known = missing.into_iter().map(|tree| tree.id);
        self.scopes.extend(known.zip(ids));
        if let Some(name) = load.new_collection {
            let doc = Doc::Collection(CollectionDoc {
                name: name.trim().to_owned(),
                ..CollectionDoc::default()
            });
            let id = files.add(doc, &Place::default())?;
            self.created.push(id.clone());
            place = Place {
                parent: Some(id),
                index: None,
            };
        }
        let is_environment = |tree: &Tree| tree.doc.kind() == Kind::Environment;
        let (environments, others): (Vec<Tree>, Vec<Tree>) =
            load.items.iter().cloned().partition(is_environment);
        // Environment có danh sách riêng, nên chỗ được chọn chỉ là của chúng khi không có gì khác.
        let aside = Place::default();
        let own_place = if others.is_empty() { &place } else { &aside };
        // Chúng vào trước, vì collection chỉ được nhắc tới những environment đã có ở đây.
        let mut environments = self.insert(files, &environments, own_place)?.into_iter();
        let others: Vec<Tree> = others
            .iter()
            .map(|tree| with_known_environments(files, tree))
            .collect();
        let mut others = self.insert(files, &others, &place)?.into_iter();
        for (old, tree) in load.old.into_iter().zip(&load.items) {
            let ids = if is_environment(tree) {
                &mut environments
            } else {
                &mut others
            };
            let Some(id) = ids.next() else { break };
            if matches!(tree.doc.kind(), Kind::Collection | Kind::Environment) {
                self.scopes.push((old.clone(), id.clone()));
            }
            if let Some((_, home)) = load.mocks.iter().find(|(mock, _)| *mock == old) {
                let yaml = &files.get(&id)?.path;
                let to = yaml.parent().unwrap_or(yaml).to_owned();
                carry_mock_files(home, &to)
                    .map_err(|source| StoreError::Io { path: to, source })?;
            }
            self.ids.push(id);
        }
        if !load.mocks.is_empty() {
            files.reload()?;
        }
        Ok(())
    }

    fn insert(
        &mut self,
        files: &mut Workspace,
        trees: &[Tree],
        place: &Place,
    ) -> Result<Vec<String>, StoreError> {
        let ids = files.insert_all(trees, place)?;
        self.created.extend_from_slice(&ids);
        Ok(ids)
    }

    /// Hỏng giữa chừng thì nơi nhận phải y như chưa có gì xảy ra.
    fn drop_all(&self, files: &mut Workspace, bin: &Path) {
        for id in self.created.iter().rev() {
            let _ = files.remove(id, bin);
        }
        let _ = std::fs::remove_dir_all(bin);
    }
}

/// Collection chỉ được nhắc tới những environment mà nơi nhận có.
fn with_known_environments(files: &Workspace, tree: &Tree) -> Tree {
    let mut tree = tree.clone();
    if let Doc::Collection(doc) = tree.doc.as_ref()
        && !doc.environments.is_empty()
    {
        let mut doc = doc.clone();
        doc.environments.retain(|id| files.get(id).is_ok());
        tree.doc = Doc::Collection(doc).into();
    }
    tree
}

/// Giá trị riêng của máy này đi theo, trừ giá trị bí mật. Trả về những bí mật bị để lại.
pub(super) async fn carry_values(
    source: &Ctx,
    target: &Ctx,
    scopes: &[(String, String)],
) -> Result<Vec<LeftVariables>, ApiError> {
    let from = &source.space()?.id;
    let to = &target.space()?.id;
    for (old, new) in scopes {
        for (name, value) in source.db().local_values(from, old)? {
            target
                .db()
                .set_local_value(to, new, &name, value.as_ref())?;
        }
    }
    let ids: Vec<String> = scopes.iter().map(|(old, _)| old.clone()).collect();
    left_secrets(source, ids).await
}

pub(super) async fn left_secrets(
    source: &Ctx,
    scopes: Vec<String>,
) -> Result<Vec<LeftVariables>, ApiError> {
    let named = source
        .files(move |files| {
            let mut named = vec![];
            for id in scopes {
                named.push((files.get(&id)?.doc.name().to_owned(), id));
            }
            Ok(named)
        })
        .await?;
    let mut left = vec![];
    for (name, id) in named {
        let saved = source.db().secrets(&source.secret_owner(&id)?)?;
        if !saved.is_empty() {
            left.push(LeftVariables {
                name,
                variables: saved.into_iter().map(|row| row.name).collect(),
            });
        }
    }
    Ok(left)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct UndoTransfer {
    from: Option<String>,
    to: Option<String>,
    created: Vec<String>,
    trash: Vec<String>,
    files: Option<Vec<String>>,
}

/// Đưa về như trước lần chuyển. Bản ở nơi nhận vào thùng rác, vì có thể nó đã được sửa thêm.
async fn undo(ctx: Ctx, params: UndoTransfer) -> Result<(), ApiError> {
    let source = ctx.at(params.from).await?;
    let target = ctx.at(params.to).await?;
    take_back(&source, &target, &params.created, &params.trash).await?;
    let roots = (source.space()?.root.clone(), target.space()?.root.clone());
    carry::take_back(roots.0, roots.1, params.files.unwrap_or_default()).await
}

pub(crate) async fn take_back(
    source: &Ctx,
    target: &Ctx,
    created: &[String],
    trashed: &[String],
) -> Result<(), ApiError> {
    // Đưa về trước rồi mới bỏ ở nơi nhận, để lỡ hỏng thì vẫn còn ít nhất một bản trong cây.
    for id in trashed.iter().rev() {
        trash::bring_back(source, id).await?;
    }
    let folder = trash::folder(target)?;
    let created = created.to_vec();
    let (thrown, failure) = target
        .files(move |files| {
            let here: Vec<String> = created
                .into_iter()
                .filter(|id| files.get(id).is_ok())
                .collect();
            Ok(trash::throw(files, &here, &folder))
        })
        .await?;
    trash::remember(target, &thrown)?;
    failure.map_or(Ok(()), |error| Err(error.into()))
}
