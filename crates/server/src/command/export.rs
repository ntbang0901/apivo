//! `export`.

use std::path::{PathBuf, absolute};

use crate::{door::error::Trouble, ops::export};

pub async fn export(
    data: PathBuf,
    workspace: String,
    to: PathBuf,
    from: Option<PathBuf>,
) -> Result<String, Trouble> {
    let to = absolute(to)?;
    let target = to.clone();
    let done = tokio::task::spawn_blocking(move || {
        export::export(&data, from.as_deref(), &workspace, &target)
    })
    .await
    .map_err(|error| Trouble::Internal(error.to_string()))??;
    let mut text = format!(
        "Exported {:?}: {} items written to {}\nOpen that folder in the app, or keep it in Git.",
        done.workspace,
        done.items,
        to.display()
    );
    if done.attachments > 0 {
        text += &format!(
            "\n{} attached files are only on the server and in its backups.",
            done.attachments
        );
    }
    if done.left_out.is_empty() {
        return Ok(text);
    }
    for (id, why) in &done.left_out {
        text += &format!("\nLeft out {id}: {why}");
    }
    let count = done.left_out.len();
    Err(Trouble::invalid(format!(
        "{text}\n{count} items could not be written"
    )))
}
