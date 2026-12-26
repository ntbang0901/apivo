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
    let dir = group.rsplit_once('/').map_or("", |(dir, _)| dir);
    path.starts_with(dir) && path[dir.len()..].starts_with('/') && path != group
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
        .any(|item| holds(other, item) || carries(item, other))
}

/// `group` là chỗ chứa mới của `item`, chưa có trong commit cuối.
fn holds(group: &Item, item: &Item) -> bool {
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

/// Trước khi bỏ thay đổi: những thứ phải đưa về cùng vì chỉ đổi chỗ theo một nhóm được chọn. Từ
/// chối khi việc bỏ sẽ để lại file trong thư mục không còn file mô tả.
pub(super) fn dragged(
    root: &Path,
    chosen: &[Item],
    rest: Vec<Item>,
) -> Result<Vec<Item>, ApiError> {
    let (dragged, rest): (Vec<Item>, Vec<Item>) = rest.into_iter().partition(|other| {
        other.change.action == ChangeAction::Moved && chosen.iter().any(|item| carries(item, other))
    });
    let restored: Vec<&str> = chosen
        .iter()
        .chain(&dragged)
        .filter_map(|item| Some(item.old.as_ref()?.path.as_str()))
        .collect();
    for item in chosen {
        let name = &item.change.name;
        if let Some(old) = &item.old {
            let is_homeless = homes(&old.path).iter().any(|home| {
                let file = group_file(home);
                !root.join(&file).is_file() && !restored.contains(&file.as_str())
            });
            if is_homeless {
                return Err(ApiError::refused(format!(
                    "“{name}” đổi chỗ cùng folder chứa nó. Hãy bỏ thay đổi của folder đó"
                )));
            }
        }
        if item.change.action == ChangeAction::Added && is_group(item) {
            let guest = rest
                .iter()
                .find(|other| other.old.is_some() && holds(item, other));
            if let Some(guest) = guest {
                return Err(ApiError::refused(format!(
                    "“{name}” mới thêm đang chứa “{}” chuyển từ chỗ khác vào. Hãy chuyển nó ra trước",
                    guest.change.name
                )));
            }
        }
    }
    Ok(dragged)
}
