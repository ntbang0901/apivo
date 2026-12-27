use crate::{Op, Outcome, Place};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    See,
    Edit,
    Create,
    Remove,
}

/// Quyền của người gửi, hỏi theo phần tử ngoài cùng.
pub trait Rights {
    /// Với `Create` thì `root` là ID sắp tạo, tức là hỏi cả workspace.
    fn may(&self, root: &str, want: Want) -> bool;
}

#[derive(Clone, Debug)]
pub struct Row {
    pub kind: String,
    pub root: String,
    pub place: Place,
    pub content_rev: i64,
    pub place_rev: i64,
    pub deleted: bool,
}

/// Cây của một workspace như server đang có.
pub trait Tree {
    fn row(&self, id: &str) -> Option<Row>;
    fn has_children(&self, id: &str) -> bool;
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// Việc này đã xong từ trước.
    Already(Outcome),
    /// Ghi được, với `root` là phần tử ngoài cùng sau khi ghi.
    Write { root: String },
}

/// Một thay đổi có vào được không. Loại phần tử ngoài cùng quyết định bảng vai trò, nên nó không đổi
/// được sau khi tạo.
pub fn judge(tree: &impl Tree, rights: &impl Rights, op: &Op) -> Result<Verdict, Outcome> {
    let now = tree.row(&op.id);
    if let Some(now) = &now {
        if !rights.may(&now.root, Want::See) {
            return Err(Outcome::Taken);
        }
        let want = if op.delete { Want::Remove } else { Want::Edit };
        if !rights.may(&now.root, want) {
            return Err(Outcome::Denied);
        }
        if op.delete && now.deleted {
            return Ok(Verdict::Already(Outcome::Done {
                content_rev: now.content_rev,
                place_rev: now.place_rev,
            }));
        }
        // Đụng tới phần nào thì phần đó phải còn đúng bản máy khách đã thấy. Xóa và làm sống lại thì
        // đụng cả hai.
        let content = op.content.is_some() || op.delete || now.deleted;
        let place = op.place.is_some() || op.delete || now.deleted;
        if (content && op.base_content != Some(now.content_rev))
            || (place && op.base_place != Some(now.place_rev))
        {
            return Err(Outcome::Stale);
        }
        let top = now.root == op.id;
        if top && op.content.is_some() && op.kind != now.kind {
            return Err(Outcome::Invalid);
        }
    } else if op.content.is_none() || op.place.is_none() {
        // Gói mang đủ cả nội dung lẫn chỗ thì tạo lại được thứ đã xóa lâu tới mức server quên.
        return Err(Outcome::Stale);
    }
    if op.delete && tree.has_children(&op.id) {
        return Err(Outcome::HasChildren);
    }
    let mut root = now
        .as_ref()
        .map_or_else(|| op.id.clone(), |now| now.root.clone());
    // Sống lại mà không nói chỗ là về chỗ cũ: cha có thể đã bị xóa, hay đã sang nơi người này không sửa được.
    let back = now
        .as_ref()
        .filter(|now| now.deleted && !op.delete)
        .map(|now| &now.place);
    if let Some(place) = op.place.as_ref().or(back) {
        root = op.id.clone();
        let mut up = place.parent.clone();
        // Cây hỏng sẵn thành vòng thì cũng không được treo ở đây.
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = up {
            if id == op.id || !seen.insert(id.clone()) {
                return Err(Outcome::Cycle);
            }
            match tree.row(&id) {
                Some(row) if !row.deleted && rights.may(&row.root, Want::See) => {
                    root = id;
                    up = row.place.parent;
                }
                _ => return Err(Outcome::ParentGone),
            }
        }
        let want = if root == op.id {
            Want::Create
        } else {
            Want::Edit
        };
        if !rights.may(&root, want) {
            return Err(Outcome::Denied);
        }
    }
    Ok(Verdict::Write { root })
}

#[cfg(test)]
mod tests;
