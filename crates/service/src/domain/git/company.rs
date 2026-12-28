//! Folder và collection đổi chỗ, mới thêm hay bị xóa thì không đứng riêng được với thứ bên trong.
//! Tách ra là có file nằm trong thư mục không còn file mô tả.

use std::path::Path;

use s1post_store::Kind;

use super::changes::{ChangeAction, Item, group_file, homes};
use crate::ApiError;

fn is_group(item: &Item) -> bool {
    matches!(item.change.kind, Some(Kind::Collection | Kind::Folder))
}

fn inside(path: &str, group: &str) -> bool {
    is_under(path, dir_of(group)) && path != group
}

/// `rest` phải đi cùng `chosen` khi commit: chỗ chứa mới của chúng, và thứ nằm trong những nhóm đã
/// đổi chỗ hay bị xóa.
pub(super) fn join(chosen: &mut Vec<Item>, mut rest: Vec<Item>) {
    loop {
        let (joining, staying): (Vec<Item>, Vec<Item>) =
            rest.into_iter().partition(|other| needed(chosen, other));
        rest = staying;
        if joining.is_empty() {
            return;
        }
        chosen.extend(joining);
    }
}

fn needed(chosen: &[Item], other: &Item) -> bool {
    chosen
        .iter()
        .any(|item| holds(other, item) || carries(item, other) || shares_file(item, other))
}

/// Tên file cũ của mục này đã thành file của mục kia, nên commit riêng thì chỉ được nửa vời.
fn shares_file(item: &Item, other: &Item) -> bool {
    let paths = &other.change.paths;
    item.change.paths.iter().any(|path| paths.contains(path))
}

/// `group` là chỗ chứa mới của `item`, chưa có trong commit cuối.
pub(super) fn holds(group: &Item, item: &Item) -> bool {
    let is_new = matches!(
        group.change.action,
        ChangeAction::Added | ChangeAction::Moved
    );
    match (&group.new, &item.new) {
        (Some(group_file), Some(item_file)) => {
            is_new && is_group(group) && inside(&item_file.path, &group_file.path)
        }
        _ => false,
    }
}

/// `item` nằm trong `group` và đổi chỗ hay bị xóa cùng nó.
fn carries(group: &Item, item: &Item) -> bool {
    let is_gone = matches!(
        group.change.action,
        ChangeAction::Moved | ChangeAction::Removed
    );
    let went = matches!(
        item.change.action,
        ChangeAction::Moved | ChangeAction::Removed
    );
    match (&group.old, &item.old) {
        (Some(group_file), Some(item_file)) => {
            is_gone && went && is_group(group) && inside(&item_file.path, &group_file.path)
        }
        _ => false,
    }
}

/// Một file không bị bỏ thay đổi, chỉ đổi chỗ theo nhóm chứa nó.
pub(super) struct Drag {
    pub from: String,
    pub to: String,
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn is_under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Trước khi bỏ thay đổi: những file phải đi cùng vì nhóm chứa chúng về lại chỗ cũ. Từ chối khi việc
/// bỏ sẽ để lại file trong thư mục không còn file mô tả, hay phải đè lên file của mục khác.
pub(super) fn dragged(
    root: &Path,
    chosen: &[Item],
    mut rest: Vec<Item>,
) -> Result<Vec<Drag>, ApiError> {
    // Thư mục đang đứng và thư mục sẽ về, của mọi nhóm đổi chỗ.
    let mut homes_back: Vec<(String, String)> = chosen
        .iter()
        .filter(|item| is_group(item) && item.change.action == ChangeAction::Moved)
        .filter_map(|item| {
            let (old, new) = (item.old.as_ref()?, item.new.as_ref()?);
            Some((dir_of(&new.path).to_owned(), dir_of(&old.path).to_owned()))
        })
        .collect();
    // Nhóm ngoài đứng trước nhóm trong, file mô tả đứng trước file khác.
    rest.sort_by_key(|item| {
        let path = item.new.as_ref().map_or("", |new| &new.path);
        (homes(path).len(), !is_group(item))
    });
    let mut dragged = vec![];
    let mut staying = vec![];
    for item in rest {
        let back = item.new.as_ref().and_then(|new| {
            let nearest = homes_back
                .iter()
                .filter(|(now, _)| is_under(&new.path, now))
                .max_by_key(|(now, _)| now.len());
            nearest.map(|(now, then)| (new.path.clone(), now.len(), then.clone()))
        });
        let Some((from, prefix, then)) = back else {
            staying.push(item);
            continue;
        };
        let old = item.old.as_ref().map(|old| old.path.clone());
        let to = old
            .filter(|old| is_under(old, &then))
            .unwrap_or_else(|| format!("{then}{}", &from[prefix..]));
        if is_group(&item) {
            homes_back.push((dir_of(&from).to_owned(), dir_of(&to).to_owned()));
        }
        dragged.push(Drag { from, to });
    }
    let restored: Vec<&str> = chosen
        .iter()
        .filter_map(|item| Some(item.old.as_ref()?.path.as_str()))
        .chain(dragged.iter().map(|drag| drag.to.as_str()))
        .collect();
    for item in chosen {
        refuse_homeless(root, item, &restored)?;
        if item.change.action == ChangeAction::Added && is_group(item) {
            refuse_guests(item, &staying)?;
        }
    }
    let taken = staying.iter().find(|other| {
        let path = other.new.as_ref().map_or("", |new| &new.path);
        restored.contains(&path)
    });
    match taken {
        Some(other) => Err(ApiError::refused(format!(
            "the old file name now belongs to “{}”. Discard the changes of both, or rename that item first",
            other.change.name
        ))),
        None => Ok(dragged),
    }
}

fn refuse_homeless(root: &Path, item: &Item, restored: &[&str]) -> Result<(), ApiError> {
    let Some(old) = &item.old else { return Ok(()) };
    let is_homeless = homes(&old.path).iter().any(|home| {
        let file = group_file(home);
        !root.join(&file).is_file() && !restored.contains(&file.as_str())
    });
    if is_homeless {
        return Err(ApiError::refused(format!(
            "“{}” moved along with its folder. Discard that folder's changes",
            item.change.name
        )));
    }
    Ok(())
}

fn refuse_guests(group: &Item, staying: &[Item]) -> Result<(), ApiError> {
    let guest = staying
        .iter()
        .find(|other| other.old.is_some() && holds(group, other));
    match guest {
        Some(guest) => Err(ApiError::refused(format!(
            "the new “{}” holds “{}”, moved in from elsewhere. Move it out first",
            group.change.name, guest.change.name
        ))),
        None => Ok(()),
    }
}
