//! Đặt những gì đã đọc vào workspace theo lựa chọn của người dùng.

mod collections;
mod environments;

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use s1post_exchange::{Bundle, DataFile, Note};
use s1post_store::{Doc, Kind, Tree, VariableDoc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    ImportId,
    env_file::EnvValue,
    journal::{self, Desk, Done},
    note::Places,
    plan::{Plan, Row},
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
#[serde(rename_all = "camelCase")]
pub(super) struct ImportDone {
    /// Những gì vừa thêm hay thay, theo thứ tự trong bản kế hoạch.
    items: Vec<ImportedItem>,
    /// Số biến toàn cục đã thêm hoặc sửa.
    globals: usize,
    /// Số mẫu header đã thêm.
    header_presets: usize,
    notes: Vec<DoneNote>,
    /// Số lời chú không nằm trong `notes` vì đã quá nhiều.
    unlisted: usize,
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

/// Những mục đứng một mình trong nguồn, chưa nằm trong collection nào.
fn lone(bundle: &Bundle) -> Vec<Doc> {
    let requests = bundle.requests.iter().cloned().map(Box::new);
    let requests = requests.map(Doc::Request);
    requests.chain(bundle.others.iter().cloned()).collect()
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
    /// File dữ liệu của file đang nhập phải ghi dưới tên khác: tên trong bản đọc, tên trên đĩa.
    renamed: HashMap<String, String>,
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
            renamed: HashMap::new(),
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
        self.environments(&jobs, &plan.environment_names())?;
        let mut groups: BTreeMap<&str, Vec<Doc>> = BTreeMap::new();
        for (job, (row, bundle, choice)) in jobs.iter().enumerate() {
            self.job = Some(job);
            if choice.collections.iter().any(|take| *take != Take::Skip) {
                self.data_files(&row.name, &bundle.files)?;
            }
            for (tree, take) in bundle.collections.iter().zip(&choice.collections) {
                self.collection(tree, *take, choice.place.as_deref(), &row.name)?;
            }
            if choice.requests {
                match (&choice.place, &choice.group) {
                    (Some(place), _) => self.items(lone(bundle), place)?,
                    (None, Some(name)) => {
                        groups.entry(name.trim()).or_default().extend(lone(bundle));
                    }
                    (None, None) => {
                        return Err(ApiError::invalid("chưa chọn nơi chứa các request"));
                    }
                }
            }
            self.globals(&bundle.globals, choice.globals)?;
            self.done.header_presets += self.desk.add_presets(&bundle.header_presets)?;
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
            self.done.unlisted += bundle.unlisted;
        }
        Ok(())
    }

    /// Bản sao cùng tên với bản đang có thì thêm "(bản sao)" để còn phân biệt được.
    fn name_copy(&self, name: &mut String, old: Option<&str>) -> Result<(), ApiError> {
        if let Some(old) = old
            && self.desk.files.get(old)?.doc.name() == name
        {
            *name = copy_name(self.desk.files, old, None)?;
        }
        Ok(())
    }

    fn data_files(&mut self, file: &str, data: &[DataFile]) -> Result<(), ApiError> {
        self.renamed.clear();
        for one in data {
            let name = self.desk.add_file(&one.path, &one.text)?;
            if name != one.path {
                self.done.notes.push(DoneNote {
                    file: file.to_owned(),
                    place: one.path.clone(),
                    text: format!("workspace đã có file cùng tên nên dữ liệu được ghi vào {name}"),
                    item: None,
                });
                self.renamed.insert(one.path.clone(), name);
            }
        }
        Ok(())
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
