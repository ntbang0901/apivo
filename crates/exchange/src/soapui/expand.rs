//! Đổi cú pháp property `${…}` của SoapUI thành `{{biến}}`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::groovy;
use crate::legacy::variables::{Variables, clean};

/// Nơi một property được khai: project, test suite, test case hay một bước `properties`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    #[default]
    Project,
    Suite(usize),
    Case(usize, usize),
    Step(usize, usize, String),
}

pub struct Declared {
    pub owner: Owner,
    /// Tên của chủ, dùng làm tiền tố khi trùng tên.
    pub label: String,
    pub name: String,
    pub value: String,
}

/// Tên biến của từng property.
#[derive(Default)]
pub struct Names {
    map: HashMap<(Owner, String), String>,
    /// Tên property phải thêm tiền tố vì trùng ở nhiều cấp.
    pub renamed: BTreeSet<String>,
}

impl Names {
    /// Đặt tên biến cho mọi property và thêm chúng vào `variables`.
    pub fn assign(declared: &[Declared], variables: &mut Variables) -> Self {
        let mut owners: BTreeMap<&str, BTreeSet<&Owner>> = BTreeMap::new();
        for one in declared {
            owners.entry(&one.name).or_default().insert(&one.owner);
        }
        let mut names = Self::default();
        for one in declared {
            let is_shared = owners
                .get(one.name.as_str())
                .is_some_and(|all| all.len() > 1);
            let wanted = match &one.owner {
                Owner::Project => one.name.clone(),
                _ if !is_shared => one.name.clone(),
                _ => {
                    names.renamed.insert(one.name.clone());
                    format!(
                        "{}_{}",
                        one.label.split_whitespace().collect::<Vec<_>>().join("_"),
                        one.name
                    )
                }
            };
            let used = variables.add(&wanted, &one.value);
            names
                .map
                .insert((one.owner.clone(), one.name.clone()), used);
        }
        names
    }

    pub fn of(&self, owner: &Owner, name: &str) -> String {
        match self.map.get(&(owner.clone(), name.to_owned())) {
            Some(found) => found.clone(),
            None => clean(name),
        }
    }

    pub fn declares(&self, owner: &Owner, name: &str) -> bool {
        self.map.contains_key(&(owner.clone(), name.to_owned()))
    }
}

/// Chỗ đứng của đoạn chữ đang được đổi.
#[derive(Clone, Default)]
pub struct Scope {
    pub suite: Option<usize>,
    pub case: Option<(usize, usize)>,
    /// Tên bước theo loại, trong test case hiện tại.
    pub properties: Vec<String>,
    pub sources: Vec<String>,
    pub steps: Vec<String>,
    /// Bước "Run TestCase": (tên bước, suite, thứ tự của test case được gọi).
    pub calls: Vec<(String, usize, usize)>,
    /// Bước sinh ra giá trị mà app chưa tính được, như Groovy.
    pub computing: Vec<String>,
    /// Biến mà bước sinh dữ liệu tính được.
    pub generated: Vec<String>,
    pub case_name: String,
    /// Đang dựng một request, nên có chỗ đặt code tính trước khi gửi.
    pub in_request: bool,
}

/// Request sau cần một phần response của bước trước: `${Đăng nhập#Response#//token}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromResponse {
    pub step: String,
    pub path: String,
    pub variable: String,
}

#[derive(Default)]
pub struct Expanded {
    pub from_responses: Vec<FromResponse>,
    /// Số biến app đã đặt tên, để test case được gọi không đặt trùng.
    pub serial: usize,
    /// Biến phải tính trước khi gửi request đang dựng: (tên, biểu thức JavaScript).
    pub computed: Vec<(String, String)>,
    /// Biến thay cho những kết quả app chưa tính được, khai sẵn để người dùng điền.
    pub unfilled: BTreeSet<String>,
    pub notes: BTreeSet<String>,
}

pub fn expand(text: &str, scope: &Scope, names: &Names, found: &mut Expanded) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let inside = &rest[start + 2..];
        let Some(end) = matching(inside) else {
            out.push_str(&rest[start..]);
            return out;
        };
        out.push_str(&reference(&inside[..end], scope, names, found));
        rest = &inside[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Vị trí của `}` đóng, vì biểu thức Groovy có ngoặc lồng nhau.
fn matching(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, letter) in text.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(at),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn reference(inside: &str, scope: &Scope, names: &Names, found: &mut Expanded) -> String {
    let braced = |name: &str| format!("{{{{{name}}}}}");
    if let Some(code) = inside.strip_prefix('=') {
        match groovy::translate(code, &scope.case_name) {
            Some(groovy::Value::Text(text)) => return text,
            Some(groovy::Value::Script(script)) if scope.in_request => {
                found.serial += 1;
                let variable = format!("groovy_{}", found.serial);
                found.computed.push((variable.clone(), script));
                return braced(&variable);
            }
            _ => {}
        }
        found.notes.insert(
            "có biểu thức Groovy ${=…}, app không tính được nên giữ nguyên. Hãy thay bằng biến hoặc \
             biến động như {{$guid}}"
                .into(),
        );
        return format!("${{{inside}}}");
    }
    if let Some(rest) = inside.strip_prefix('#') {
        let (level, name) = rest.split_once('#').unwrap_or(("", rest));
        let owner = match level {
            "Project" => Some(Owner::Project),
            "TestSuite" => scope.suite.map(Owner::Suite),
            "TestCase" => scope.case.map(|(suite, case)| Owner::Case(suite, case)),
            "Global" | "System" | "Env" => {
                found.notes.insert(format!(
                    "property {level} nằm ngoài project: điền giá trị cho biến cùng tên"
                ));
                None
            }
            _ => None,
        };
        return braced(&owner.map_or_else(|| clean(name), |owner| names.of(&owner, name)));
    }
    let Some((step, rest)) = inside.split_once('#') else {
        return braced(&plain(inside, scope, names));
    };
    if scope.sources.iter().any(|one| one == step) {
        return braced(&clean(rest));
    }
    if scope.properties.iter().any(|one| one == step)
        && let Some((suite, case)) = scope.case
    {
        return braced(&names.of(&Owner::Step(suite, case, step.to_owned()), rest));
    }
    if let Some(&(_, suite, case)) = scope.calls.iter().find(|one| one.0 == step) {
        return braced(&names.of(&Owner::Case(suite, case), rest));
    }
    let response = ["Response#", "ResponseAsXml#"];
    if let Some(path) = response.iter().find_map(|one| rest.strip_prefix(one))
        && scope.steps.iter().any(|one| one == step)
    {
        let known = found
            .from_responses
            .iter()
            .find(|one| one.step == step && one.path == path);
        let variable = match known {
            Some(known) => known.variable.clone(),
            None => {
                let base = step.split_whitespace().collect::<Vec<_>>().join("_");
                found.serial += 1;
                let variable = clean(&format!("{base}_{}", found.serial));
                found.from_responses.push(FromResponse {
                    step: step.to_owned(),
                    path: path.to_owned(),
                    variable: variable.clone(),
                });
                variable
            }
        };
        return braced(&variable);
    }
    let variable = clean(&inside.replace('#', "_"));
    if scope.generated.contains(&variable) {
        return braced(&variable);
    }
    found.notes.insert(format!(
        "${{{inside}}} chưa chuyển được nên thành biến {{{{{variable}}}}} để điền"
    ));
    found.unfilled.insert(variable.clone());
    braced(&variable)
}

/// `${tên}`: property của test case, rồi test suite, rồi project.
fn plain(name: &str, scope: &Scope, names: &Names) -> String {
    let owners = [
        scope.case.map(|(suite, case)| Owner::Case(suite, case)),
        scope.suite.map(Owner::Suite),
        Some(Owner::Project),
    ];
    owners
        .into_iter()
        .flatten()
        .find(|owner| names.declares(owner, name))
        .map_or_else(|| clean(name), |owner| names.of(&owner, name))
}
