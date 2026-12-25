use std::sync::Arc;

use s1post_core::Auth;
use s1post_model::{Collection, Event, Folder, Item, Listen, Node, RequestDef, Settings};
use s1post_script::Phase;

/// Chạy những request nào, theo thứ tự nào.
///
/// Mỗi mục là ID, tên, hoặc đường dẫn kiểu `Folder/Folder con/Request`. Chọn folder là chọn mọi
/// request trong đó.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    All,
    /// Chạy theo thứ tự trong collection, mỗi request một lần.
    Only(Vec<String>),
    /// Chạy theo đúng thứ tự đã ghi, được phép lặp lại.
    InOrder(Vec<String>),
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("không có folder hay request nào tên \"{0}\"")]
    NotFound(String),
    #[error("collection không có request nào để chạy")]
    Empty,
}

/// Cho biết một sự kiện thuộc request nào.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: String,
    pub name: String,
    /// Tên collection, rồi tới các folder từ ngoài vào trong.
    pub parents: Vec<String>,
}

/// Một request cùng mọi thứ nó nhận từ các cấp cha.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub info: Arc<ItemInfo>,
    pub request: RequestDef,
    /// Chỉ dùng khi request không tự có auth.
    pub inherited_auth: Option<Auth>,
    pub settings: Settings,
    /// Script của collection đứng đầu, của chính request đứng cuối.
    pub scripts: Vec<StepScript>,
    groups: Vec<Group>,
}

#[derive(Clone, Debug)]
pub(crate) struct StepScript {
    pub phase: Phase,
    pub source: Arc<str>,
    /// Tên collection, folder hoặc request chứa script này.
    pub owner: String,
}

#[derive(Clone, Debug)]
struct Group {
    id: Option<String>,
    /// Vị trí của folder trong cây, để hai folder trùng tên không bị coi là một.
    position: String,
    name: String,
}

/// Mọi request của collection theo thứ tự hiện trong cây.
pub(crate) fn steps(collection: &Collection) -> Vec<Step> {
    let root = Level {
        parents: vec![collection.name.clone()],
        groups: vec![],
        auth: collection.auth.clone(),
        settings: collection.settings.clone(),
        scripts: scripts(&collection.events, &collection.name),
        position: String::new(),
    };
    let mut steps = vec![];
    root.walk(&collection.nodes, &mut steps);
    steps
}

/// Số request sẽ chạy trong mỗi vòng. Dùng để báo tên gõ sai trước khi gửi gì.
pub fn count_requests(collection: &Collection, selection: &Selection) -> Result<usize, PlanError> {
    select(&steps(collection), selection).map(|(order, _)| order.len())
}

/// Request trong collection mà `info` nói tới.
pub fn find_item<'a>(collection: &'a Collection, info: &ItemInfo) -> Option<&'a Item> {
    fn look<'a>(nodes: &'a [Node], prefix: &str, id: &str) -> Option<&'a Item> {
        nodes.iter().enumerate().find_map(|(index, node)| {
            let position = format!("{prefix}/{index}");
            match node {
                Node::Folder(folder) => look(&folder.nodes, &position, id),
                Node::Item(item) => {
                    (item.id.as_deref().unwrap_or(&position) == id).then_some(item.as_ref())
                }
            }
        })
    }
    look(&collection.nodes, "", &info.id)
}

/// Những gì một cấp truyền xuống cho cấp dưới.
struct Level {
    parents: Vec<String>,
    groups: Vec<Group>,
    auth: Option<Auth>,
    settings: Settings,
    scripts: Vec<StepScript>,
    position: String,
}

impl Level {
    fn walk(&self, nodes: &[Node], steps: &mut Vec<Step>) {
        for (index, node) in nodes.iter().enumerate() {
            let position = format!("{}/{index}", self.position);
            match node {
                Node::Folder(folder) => self.enter(folder, position).walk(&folder.nodes, steps),
                Node::Item(item) => steps.push(self.step(item, position)),
            }
        }
    }

    fn enter(&self, folder: &Folder, position: String) -> Level {
        let mut groups = self.groups.clone();
        groups.push(Group {
            id: folder.id.clone(),
            position: position.clone(),
            name: folder.name.clone(),
        });
        Level {
            parents: [&self.parents[..], std::slice::from_ref(&folder.name)].concat(),
            groups,
            auth: folder.auth.clone().or_else(|| self.auth.clone()),
            settings: folder.settings.over(&self.settings),
            scripts: self.scripts_with(&folder.events, &folder.name),
            position,
        }
    }

    fn step(&self, item: &Item, position: String) -> Step {
        Step {
            info: Arc::new(ItemInfo {
                // File cũ có thể thiếu ID. Vị trí trong cây thay được vì nó không đổi trong một lần chạy.
                id: item.id.clone().unwrap_or(position),
                name: item.name.clone(),
                parents: self.parents.clone(),
            }),
            request: item.request.clone(),
            inherited_auth: self.auth.clone(),
            settings: item.settings.over(&self.settings),
            scripts: self.scripts_with(&item.events, &item.name),
            groups: self.groups.clone(),
        }
    }

    fn scripts_with(&self, events: &[Event], owner: &str) -> Vec<StepScript> {
        let mut all = self.scripts.clone();
        all.extend(scripts(events, owner));
        all
    }
}

fn scripts(events: &[Event], owner: &str) -> Vec<StepScript> {
    events
        .iter()
        .filter(|event| !event.disabled && !event.source.trim().is_empty())
        .filter_map(|event| {
            let phase = match event.listen {
                Listen::PreRequest => Phase::PreRequest,
                Listen::Test => Phase::Test,
                Listen::Other(_) => return None,
            };
            Some(StepScript {
                phase,
                source: event.source.as_str().into(),
                owner: owner.to_owned(),
            })
        })
        .collect()
}

/// Các vị trí trong `steps` sẽ chạy, kèm lời nhắc khi một tên khớp nhiều chỗ.
pub(crate) fn select(
    steps: &[Step],
    selection: &Selection,
) -> Result<(Vec<usize>, Vec<String>), PlanError> {
    let mut notes = vec![];
    let mut gather = |keys: &[String]| -> Result<Vec<usize>, PlanError> {
        let mut chosen = vec![];
        for key in keys {
            let found = find(steps, key).ok_or_else(|| PlanError::NotFound(key.clone()))?;
            if found.others > 0 {
                notes.push(format!(
                    "có {} chỗ tên \"{key}\", chỉ chạy chỗ đầu tiên. Ghi cả đường dẫn để chọn chỗ khác",
                    found.others + 1
                ));
            }
            chosen.extend(found.steps);
        }
        Ok(chosen)
    };
    let chosen = match selection {
        Selection::All => (0..steps.len()).collect(),
        Selection::InOrder(keys) => gather(keys)?,
        Selection::Only(keys) => {
            let mut chosen = gather(keys)?;
            chosen.sort_unstable();
            chosen.dedup();
            chosen
        }
    };
    if chosen.is_empty() {
        return Err(PlanError::Empty);
    }
    Ok((chosen, notes))
}

struct Found {
    steps: Vec<usize>,
    /// Số chỗ khác cũng khớp tên này.
    others: usize,
}

/// ID thắng tên, tên thắng đường dẫn. Cùng loại thì lấy chỗ đầu tiên, giống Newman.
fn find(steps: &[Step], key: &str) -> Option<Found> {
    let by_id = targets(steps, |target| target.id == Some(key));
    let by_name = targets(steps, |target| target.name == key);
    let by_path = targets(steps, |target| target.path == key);
    let mut matches = [by_id, by_name, by_path]
        .into_iter()
        .find(|m| !m.is_empty())?;
    let others = matches.len() - 1;
    Some(Found {
        steps: matches.swap_remove(0),
        others,
    })
}

/// Một folder hoặc request, là thứ người dùng gọi tên được.
struct Target<'a> {
    id: Option<&'a str>,
    name: &'a str,
    path: String,
}

/// Mỗi phần tử trả về là các request của một folder hoặc của một request khớp điều kiện.
fn targets(steps: &[Step], matches: impl Fn(&Target<'_>) -> bool) -> Vec<Vec<usize>> {
    let mut found: Vec<(&str, Vec<usize>)> = vec![];
    for (index, step) in steps.iter().enumerate() {
        let mut path = String::new();
        for group in &step.groups {
            path = join(&path, &group.name);
            let target = Target {
                id: group.id.as_deref(),
                name: &group.name,
                path: path.clone(),
            };
            if matches(&target) {
                match found
                    .iter_mut()
                    .find(|(position, _)| *position == group.position)
                {
                    Some((_, members)) => members.push(index),
                    None => found.push((&group.position, vec![index])),
                }
            }
        }
        let target = Target {
            id: Some(&step.info.id),
            name: &step.info.name,
            path: join(&path, &step.info.name),
        };
        if matches(&target) {
            found.push(("", vec![index]));
        }
    }
    found.into_iter().map(|(_, members)| members).collect()
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}/{name}")
    }
}

/// Request mà `setNextRequest` chỉ tới: theo ID trước, rồi theo tên, trùng tên thì lấy cái cuối.
pub(crate) fn find_next(steps: &[Step], order: &[usize], key: &str) -> Option<usize> {
    let last = |matches: &dyn Fn(&ItemInfo) -> bool| {
        order.iter().rposition(|&index| matches(&steps[index].info))
    };
    last(&|info| info.id == key).or_else(|| last(&|info| info.name == key))
}

#[cfg(test)]
mod tests;
