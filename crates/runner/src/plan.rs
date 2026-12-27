use std::{collections::HashSet, ops::Range, sync::Arc};

use s1post_core::Auth;
use s1post_model::{CallDef, Collection, Event, Folder, Item, Listen, Node, RequestDef, Settings};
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
    /// Chỗ của request trong [`items`]. ID không dùng để tra được, vì file ghép tay có thể trùng ID.
    pub index: usize,
}

/// Một request cùng mọi thứ nó nhận từ các cấp cha.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub info: Arc<ItemInfo>,
    pub request: RequestDef,
    /// Có khi mục không phải HTTP; `request` lúc đó mang địa chỉ, header và xác thực của nó.
    pub call: Option<Arc<CallDef>>,
    /// Chỉ dùng khi request không tự có auth.
    pub inherited_auth: Option<Auth>,
    /// Vị trí trong cây của nơi khai báo `inherited_auth`.
    pub auth_owner: String,
    pub settings: Settings,
    /// Script của collection đứng đầu, của chính request đứng cuối.
    pub scripts: Vec<StepScript>,
}

#[derive(Clone, Debug)]
pub(crate) struct StepScript {
    pub phase: Phase,
    pub source: Arc<str>,
    /// Tên collection, folder hoặc request chứa script này.
    pub owner: String,
}

/// Mọi request của collection theo thứ tự hiện trong cây, và những thứ người dùng gọi tên được.
#[derive(Default)]
pub(crate) struct Plan {
    pub steps: Vec<Step>,
    targets: Vec<Target>,
}

/// Một folder hoặc request.
struct Target {
    id: Option<String>,
    name: String,
    path: String,
    /// Vị trí của các request bên trong. Chúng luôn đứng liền nhau.
    steps: Range<usize>,
}

impl Plan {
    pub fn new(collection: &Collection) -> Self {
        let root = Level {
            parents: vec![collection.name.clone()],
            auth: collection.auth.clone(),
            auth_owner: String::new(),
            settings: collection.settings.clone(),
            scripts: scripts(&collection.events, &collection.name),
            position: String::new(),
        };
        let mut plan = Self::default();
        root.walk(&collection.nodes, &mut plan);
        plan
    }
}

/// Vị trí trong [`items`] của những request sẽ chạy trong mỗi vòng. Dùng để báo tên gõ sai trước khi
/// gửi gì.
pub fn places(collection: &Collection, selection: &Selection) -> Result<Vec<usize>, PlanError> {
    select(&Plan::new(collection), selection).map(|(order, _)| order)
}

/// Mọi request theo thứ tự hiện trong cây.
pub fn items(collection: &Collection) -> Vec<&Item> {
    fn gather<'a>(nodes: &'a [Node], all: &mut Vec<&'a Item>) {
        for node in nodes {
            match node {
                Node::Folder(folder) => gather(&folder.nodes, all),
                Node::Item(item) => all.push(item),
            }
        }
    }
    let mut all = vec![];
    gather(&collection.nodes, &mut all);
    all
}

/// Những gì một cấp truyền xuống cho cấp dưới.
struct Level {
    parents: Vec<String>,
    auth: Option<Auth>,
    auth_owner: String,
    settings: Settings,
    scripts: Vec<StepScript>,
    position: String,
}

impl Level {
    fn walk(&self, nodes: &[Node], plan: &mut Plan) {
        for (index, node) in nodes.iter().enumerate() {
            let position = format!("{}/{index}", self.position);
            let at = plan.targets.len();
            let first = plan.steps.len();
            let (id, name) = match node {
                Node::Folder(folder) => (folder.id.clone(), &folder.name),
                Node::Item(item) => (item.id.clone().or(Some(position.clone())), &item.name),
            };
            plan.targets.push(Target {
                id,
                name: name.clone(),
                path: [&self.parents[1..], std::slice::from_ref(name)]
                    .concat()
                    .join("/"),
                steps: first..first,
            });
            match node {
                Node::Folder(folder) => self.enter(folder, position).walk(&folder.nodes, plan),
                Node::Item(item) => plan.steps.push(self.step(item, position, first)),
            }
            plan.targets[at].steps.end = plan.steps.len();
        }
    }

    fn enter(&self, folder: &Folder, position: String) -> Level {
        let (auth, auth_owner) = match &folder.auth {
            Some(auth) => (Some(auth.clone()), position.clone()),
            None => (self.auth.clone(), self.auth_owner.clone()),
        };
        Level {
            parents: [&self.parents[..], std::slice::from_ref(&folder.name)].concat(),
            auth,
            auth_owner,
            settings: folder.settings.over(&self.settings),
            scripts: self.scripts_with(&folder.events, &folder.name),
            position,
        }
    }

    fn step(&self, item: &Item, position: String, index: usize) -> Step {
        Step {
            info: Arc::new(ItemInfo {
                // File cũ có thể thiếu ID. Vị trí trong cây thay được vì nó không đổi trong một lần chạy.
                id: item.id.clone().unwrap_or(position),
                name: item.name.clone(),
                parents: self.parents.clone(),
                index,
            }),
            request: item.request.clone(),
            call: item.call.clone().map(Arc::new),
            inherited_auth: self.auth.clone(),
            auth_owner: self.auth_owner.clone(),
            settings: item.settings.over(&self.settings),
            scripts: self.scripts_with(&item.events, &item.name),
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

/// Các vị trí trong `plan.steps` sẽ chạy, kèm lời nhắc khi tên được chọn không như người dùng nghĩ.
pub(crate) fn select(
    plan: &Plan,
    selection: &Selection,
) -> Result<(Vec<usize>, Vec<String>), PlanError> {
    let mut notes = vec![];
    let mut gather = |keys: &[String]| -> Result<Vec<usize>, PlanError> {
        let mut chosen = vec![];
        for key in keys {
            let (target, others) =
                find(plan, key).ok_or_else(|| PlanError::NotFound(key.clone()))?;
            if others > 0 {
                notes.push(format!(
                    "có {} chỗ tên \"{key}\", chỉ chạy chỗ đầu tiên. Ghi cả đường dẫn hoặc ID để chọn chỗ khác",
                    others + 1
                ));
            }
            if target.steps.is_empty() {
                notes.push(format!("folder \"{key}\" không có request nào"));
            }
            chosen.extend(target.steps.clone());
        }
        Ok(chosen)
    };
    let chosen = match selection {
        Selection::All => (0..plan.steps.len()).collect(),
        Selection::InOrder(keys) => gather(keys)?,
        Selection::Only(keys) => {
            let mut chosen = gather(keys)?;
            chosen.sort_unstable();
            chosen.dedup();
            chosen
        }
    };
    // Người dùng chỉ đích danh một folder rỗng thì không phải lỗi, giống Newman.
    if chosen.is_empty() && notes.is_empty() {
        return Err(PlanError::Empty);
    }
    Ok((chosen, notes))
}

/// Mọi request nằm trong những chỗ này. Tên không có thì bỏ qua.
pub(crate) fn chosen(plan: &Plan, keys: &[String]) -> HashSet<usize> {
    let found = keys.iter().filter_map(|key| find(plan, key));
    found.flat_map(|(target, _)| target.steps.clone()).collect()
}

/// ID thắng tên, tên thắng đường dẫn. Cùng loại thì lấy chỗ đầu tiên, giống Newman. Trả về kèm số
/// chỗ khác cũng khớp.
fn find<'a>(plan: &'a Plan, key: &str) -> Option<(&'a Target, usize)> {
    let first = |matches: &dyn Fn(&Target) -> bool| {
        let mut found = plan.targets.iter().filter(|target| matches(target));
        Some((found.next()?, found.count()))
    };
    first(&|target| target.id.as_deref() == Some(key))
        .or_else(|| first(&|target| target.name == key))
        .or_else(|| first(&|target| target.path == key))
}

/// Request mà script chỉ tới: theo ID trước, rồi theo tên, trùng tên thì lấy cái cuối. Tên rỗng không
/// chỉ tới request nào, kể cả khi có request không tên.
pub(crate) fn find_next(steps: &[Step], order: &[usize], key: &str) -> Option<usize> {
    if key.is_empty() {
        return None;
    }
    let last = |matches: &dyn Fn(&ItemInfo) -> bool| {
        order.iter().rposition(|&index| matches(&steps[index].info))
    };
    last(&|info| info.id == key).or_else(|| last(&|info| info.name == key))
}

/// Số request khác nhau cùng mang tên này.
pub(crate) fn count_named(steps: &[Step], order: &[usize], name: &str) -> usize {
    let named = order
        .iter()
        .filter(|&&index| steps[index].info.name == name);
    named.collect::<HashSet<_>>().len()
}

#[cfg(test)]
mod tests;
