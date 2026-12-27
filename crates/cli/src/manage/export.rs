//! `s1post export` và `s1post convert`: ghi ra file cho app khác, không bao giờ kèm giá trị bí mật.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Result;
use s1post_exchange::{
    Chosen,
    write::{Environment, Export, OutFile, Writer, archive, file_stem, writers},
};
use s1post_runner::Redactor;
use s1post_shared::{
    export::{self, Allowed, Gathered, Picked, PlainPart, PlainSecret},
    import::plan::Plan,
    scan::{Judge, ScanMode},
    workspace::real,
};
use s1post_store::{CollectionDoc, Doc, GLOBALS, Kind, Tree, new_id};
use serde_json::{Map, Value, json};

use super::{
    find, guard, import,
    out::Out,
    space::{self, Space},
};
use crate::{
    args::{ConvertArgs, ExportArgs, OutputArgs},
    fail::{Code, Fail},
    output::{self, Access, print},
    vault,
    workspace::root_of,
};

/// Định dạng riêng của app.
const OWN: &str = "s1post";

const EXPORTABLE: [Kind; 6] = [
    Kind::Collection,
    Kind::Folder,
    Kind::Request,
    Kind::WebSocket,
    Kind::Grpc,
    Kind::Environment,
];

pub fn run(args: &ExportArgs, space: &Space, out: &Out) -> Result<u8> {
    let writer = writer(&args.format)?;
    let ids = chosen(space, &args.places)?;
    let picked = Picked::read(&space.files, ids.as_deref())?;
    let mut known = Redactor::new();
    let store = match space.db()? {
        Some(db) => Some(space.values(db)?),
        None => None,
    };
    if let Some(store) = store {
        // Kho không đọc được thì chỉ mất phần cảnh báo, không chặn việc xuất.
        let _ = export::learn_secrets(&space.files, store, &mut known);
    }
    let allowed = Allowed {
        secrets: false,
        local_values: args.local_values,
    };
    let mut gathered = export::gather(picked, store, allowed, known)?;
    // Người dùng không gọi tên biến toàn cục, nên không có biến nào thì đừng thêm một file trống.
    if ids.is_none() {
        gathered
            .export
            .globals
            .take_if(|globals| globals.variables.is_empty());
    }
    let watch = Watch {
        judge: space.judge()?,
        blocks: space.scan_mode()? == ScanMode::Block,
    };
    write(writer, &gathered, &watch, &args.out, out)
}

/// Cách xét bí mật viết thẳng trong thứ sắp ghi ra.
struct Watch {
    judge: Judge,
    /// Workspace đang chặn: còn chỗ viết thẳng thì chưa xuất.
    blocks: bool,
}

impl Watch {
    /// Nguồn là file của một workspace thì theo mức chặn và danh sách bỏ qua của workspace đó.
    fn over(sources: &[String]) -> Result<Self> {
        let mut found: Option<Self> = None;
        let roots: BTreeSet<_> = sources
            .iter()
            .filter(|source| Path::new(source).exists())
            .filter_map(|source| root_of(&real(Path::new(source))).map(Path::to_owned))
            .collect();
        for root in roots {
            let space = space::open(Some(&root.to_string_lossy()), None)?;
            let blocks = space.scan_mode()? == ScanMode::Block;
            match &mut found {
                Some(found) => found.blocks |= blocks,
                None => {
                    found = Some(Self {
                        judge: space.judge()?,
                        blocks,
                    });
                }
            }
        }
        match found {
            Some(found) => Ok(found),
            None => Ok(Self {
                judge: Judge::new(vault::open()?.as_ref(), "", None, vec![])?,
                blocks: false,
            }),
        }
    }
}

pub async fn convert(args: &ConvertArgs, out: &Out) -> Result<u8> {
    let writer = writer(&args.to)?;
    let plan = import::read_loose(&args.sources, args.format.as_deref()).await?;
    let (picked, known) = bundled(&plan)?;
    let gathered = export::gather(picked, None, Allowed::default(), known)?;
    for note in plan
        .rows
        .iter()
        .filter_map(|row| row.outcome.as_ref().ok())
        .flat_map(|bundle| &bundle.notes)
    {
        out.note(&format!(
            "Ghi chú: {}{}",
            import::prefix(&note.place),
            note.text
        ));
    }
    write(
        writer,
        &gathered,
        &Watch::over(&args.sources)?,
        &args.out,
        out,
    )
}

fn writer(id: &str) -> Result<&'static dyn Writer> {
    let found = writers().iter().find(|writer| writer.id() == id);
    found.copied().ok_or_else(|| {
        let ids: Vec<_> = writers().iter().map(|writer| writer.id()).collect();
        Fail::usage(format!(
            "không ghi ra được định dạng \"{id}\". Có: {}",
            ids.join(", ")
        ))
        .into()
    })
}

/// `None` là cả workspace.
fn chosen(space: &Space, places: &[String]) -> Result<Option<Vec<String>>> {
    let one = |key: &String| {
        if key == GLOBALS {
            return Ok(GLOBALS.to_owned());
        }
        let what = "collection, folder, request hay environment";
        let entry = find::item(&space.files, key, &EXPORTABLE, what)?;
        Ok(entry.id.clone())
    };
    let ids: Vec<String> = places.iter().map(one).collect::<Result<_>>()?;
    Ok((!ids.is_empty()).then_some(ids))
}

/// Gom những gì đọc được từ các nguồn thành một lần xuất.
fn bundled(plan: &Plan) -> Result<(Picked, Redactor)> {
    let mut all = Export::default();
    let mut lone = vec![];
    let mut known = Redactor::new();
    let mut globals = vec![];
    for row in &plan.rows {
        let Ok(bundle) = &row.outcome else { continue };
        all.collections.extend(bundle.collections.iter().cloned());
        let requests = bundle.requests.iter().cloned();
        lone.extend(requests.map(|doc| Doc::Request(Box::new(doc))));
        lone.extend(bundle.others.iter().cloned());
        all.environments
            .extend(bundle.environments.iter().map(|doc| Environment {
                id: new_id(),
                doc: doc.clone(),
                chosen: true,
            }));
        globals.extend(bundle.globals.iter().cloned());
    }
    if !lone.is_empty() {
        let doc = CollectionDoc {
            name: import::GROUP.to_owned(),
            ..CollectionDoc::default()
        };
        let leaf = |doc| Tree {
            id: new_id(),
            doc: Arc::new(doc),
            children: vec![],
        };
        all.collections.push(Tree {
            id: new_id(),
            doc: Arc::new(Doc::Collection(doc)),
            children: lone.into_iter().map(leaf).collect(),
        });
    }
    if !globals.is_empty() {
        all.globals = Some(s1post_store::EnvironmentDoc {
            name: "Globals".to_owned(),
            variables: globals,
            ..Default::default()
        });
    }
    let title = match (all.collections.as_slice(), all.environments.as_slice()) {
        ([only], _) => only.doc.name().to_owned(),
        ([], [only]) => only.doc.name.clone(),
        ([], []) if all.globals.is_none() => return Err(import::nothing(plan).into()),
        _ => "workspace".to_owned(),
    };
    all.workspace.clone_from(&title);
    let secrets = all
        .environments
        .iter()
        .flat_map(|one| &one.doc.variables)
        .chain(all.globals.iter().flat_map(|doc| &doc.variables))
        .filter(|variable| variable.secret);
    for value in secrets.filter_map(|variable| variable.value.as_ref()) {
        known.hide(&s1post_core::value_to_text(value));
    }
    Ok((Picked::loose(all, title), known))
}

fn write(
    writer: &'static dyn Writer,
    gathered: &Gathered,
    watch: &Watch,
    target: &OutputArgs,
    out: &Out,
) -> Result<u8> {
    let options = options(writer, &target.option)?;
    let output = writer
        .write(&gathered.export, &Chosen::new(writer.options(), &options))
        .map_err(Fail::refused)?;
    if output.files.is_empty() {
        return Err(Fail::new(Code::Failed, "không có gì để xuất").into());
    }
    let plain = export::plain_secrets(gathered, &watch.judge, writer)?;
    if let Some(problem) = &watch.judge.problem {
        out.note(problem);
    }
    let held: Vec<_> = plain.iter().filter(|one| one.is_scanned()).collect();
    if watch.blocks && !held.is_empty() {
        return Err(Fail::refused(format!(
            "workspace này đang chặn bí mật viết thẳng nên chưa xuất gì:\n{}\n{}",
            guard::lines(held.into_iter().map(spot)),
            guard::HOW
        ))
        .into());
    }
    let omissions: Vec<(String, String)> = gathered
        .left_out
        .iter()
        .chain(&output.omissions)
        .map(|one| {
            let name = gathered.path_of(gathered.original(&one.item));
            (name, one.note.text())
        })
        .collect();
    let written = place(writer, gathered, output.files, target)?;

    for (name, text) in &omissions {
        out.note(&format!("Ghi chú: {}{text}", import::prefix(name)));
    }
    if !plain.is_empty() {
        out.note(
            "Mật khẩu hoặc token viết thẳng sẽ nằm trong file, hãy kiểm tra trước khi gửi đi:",
        );
        for secret in &plain {
            out.note(&format!("  {}", spot(secret)));
        }
    }
    let left_out: Vec<Value> = gathered
        .secrets
        .iter()
        .map(|one| json!({"name": one.name, "variables": one.variables}))
        .collect();
    if !left_out.is_empty() {
        let count: usize = gathered.secrets.iter().map(|one| one.variables.len()).sum();
        out.note(&format!("Không ghi giá trị của {count} biến bí mật"));
    }
    let report = json!({
        "files": written
            .files
            .iter()
            .map(|(path, content)| json!({"path": path, "content": content}))
            .collect::<Vec<_>>(),
        "omissions": omissions
            .iter()
            .map(|(name, text)| json!({"name": name, "text": text}))
            .collect::<Vec<_>>(),
        "plainSecrets": plain
            .iter()
            .map(|one| json!({"name": one.name, "pointer": one.pointer}))
            .collect::<Vec<_>>(),
        "secretsLeftOut": left_out,
    });
    match written.stdout {
        Some(content) if !out.json && !out.silent => print(&content)?,
        _ => out.emit(&report, || {
            let paths = written.files.iter().filter_map(|(path, _)| path.as_ref());
            let lines: Vec<_> = paths
                .map(|path| format!("Đã ghi {}", path.display()))
                .collect();
            lines.join("\n")
        })?,
    }
    Ok(0)
}

struct Placed {
    /// Đường dẫn đã ghi, hoặc nội dung khi không ghi ra đĩa.
    files: Vec<(Option<PathBuf>, Option<String>)>,
    stdout: Option<Vec<u8>>,
}

fn place(
    writer: &dyn Writer,
    gathered: &Gathered,
    files: Vec<OutFile>,
    target: &OutputArgs,
) -> Result<Placed> {
    let single = files.len() == 1 && !writer.is_archive();
    let Some(path) = &target.output else {
        if !single {
            let names: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
            return Err(Fail::usage(format!(
                "kết quả có {} file ({}), thêm -o <THƯ MỤC> hoặc --zip -o <FILE>",
                files.len(),
                names.join(", ")
            ))
            .into());
        }
        let bytes = files.into_iter().next().map(|file| file.bytes);
        let bytes = bytes.unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        return Ok(Placed {
            files: vec![(None, Some(text))],
            stdout: Some(bytes),
        });
    };
    let zipped = path.extension().is_some_and(|end| end == "zip");
    // File YAML của s1post đọc được ngay trong thư mục, nên chỉ gói lại khi người dùng muốn file ZIP.
    let unpacked = writer.id() == OWN && !zipped;
    let targets = if target.zip || writer.is_archive() && !unpacked {
        let path = output::inside(path, &format!("{}.zip", file_stem(&gathered.title)));
        vec![(path, archive(&files).map_err(Fail::refused)?)]
    } else if single {
        let file = files.into_iter().next();
        let file = file.map(|file| (output::inside(path, &file.path), file.bytes));
        file.into_iter().collect()
    } else {
        let inside = |file: OutFile| (path.join(&file.path), file.bytes);
        files.into_iter().map(inside).collect()
    };
    if !target.force
        && let Some((taken, _)) = targets.iter().find(|(path, _)| path.exists())
    {
        return Err(
            Fail::refused(format!("{} đã có, thêm --force để thay", taken.display())).into(),
        );
    }
    let mut written = vec![];
    for (path, bytes) in targets {
        if let Some(folder) = path.parent().filter(|one| !one.as_os_str().is_empty()) {
            std::fs::create_dir_all(folder)
                .map_err(|error| Fail::refused(format!("{}: {error}", folder.display())))?;
        }
        output::save(&path, Access::Shared, &bytes)?;
        written.push((Some(path), None));
    }
    Ok(Placed {
        files: written,
        stdout: None,
    })
}

fn options(writer: &dyn Writer, typed: &[String]) -> Result<Map<String, Value>> {
    let mut used = vec![false; typed.len()];
    let chosen = import::chosen(writer.options(), typed, &mut used)?;
    match used.iter().position(|used| !used) {
        None => Ok(chosen),
        Some(at) => Err(Fail::usage(format!(
            "định dạng {} không có lựa chọn \"{}\"",
            writer.id(),
            typed[at]
        ))
        .into()),
    }
}

/// Mật khẩu và token viết thẳng nằm trong những phần tử này hay bên trong chúng.
pub fn written_in(space: &Space, ids: &[String]) -> Result<Vec<PlainSecret>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let picked = Picked::read(&space.files, Some(ids))?;
    let gathered = export::gather(picked, None, Allowed::default(), Redactor::new())?;
    let mut found = export::plain_secrets(&gathered, &space.judge()?, writer(OWN)?)?;
    // Gom một request thì kèm cả cấp chứa nó, mà cấp chứa không phải thứ vừa được nói tới.
    found.retain(|one| {
        let line = space.files.lineage(&one.item);
        line.iter().any(|above| ids.contains(&above.id))
    });
    Ok(found)
}

/// Chỗ có chữ bí mật, nói bằng tên người dùng thấy trong app.
pub fn spot(secret: &PlainSecret) -> String {
    let part = match secret.part {
        PlainPart::Header => "header",
        PlainPart::Param => "tham số",
        PlainPart::Auth => "xác thực",
        PlainPart::Url => "địa chỉ",
        PlainPart::Body => "body",
        PlainPart::FormField => "ô của form",
        PlainPart::ScriptBefore => "script trước khi gửi",
        PlainPart::ScriptAfter => "script sau khi nhận",
        PlainPart::Check => "bảng kiểm tra",
        PlainPart::Example => "ví dụ",
        PlainPart::Variable => "biến",
        PlainPart::Message => "tin nhắn",
        PlainPart::Proxy => "proxy",
        PlainPart::Text => "tên hoặc mô tả",
    };
    let field = match secret.field.as_str() {
        "" => String::new(),
        field => format!(" {field}"),
    };
    format!("{}: {part}{field}", secret.name)
}
