//! Tìm dữ liệu của app khác ở chỗ mặc định trên máy này. Chỉ đọc khi người dùng bấm, và không ghi gì vào
//! thư mục của app khác.

mod apps;
mod system;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use self::system::System;
use crate::{ApiError, ctx::Ctx};

#[derive(Clone, Copy, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum OtherApp {
    Insomnia,
    ThunderClient,
    Bruno,
}

#[derive(Deserialize, TS)]
pub(super) struct FindData {
    app: OtherApp,
    /// `false` chỉ hỏi sẽ đọc những đâu, chưa đọc gì.
    look: bool,
}

#[derive(Debug, Default, Serialize, TS)]
pub(super) struct FoundData {
    /// Những nơi được tìm, viết gọn bằng `~` để người dùng đọc.
    searched: Vec<String>,
    places: Vec<FoundPlace>,
}

#[derive(Debug, Serialize, TS)]
pub(super) struct FoundPlace {
    /// Đường dẫn để nhập: một thư mục, hoặc file đại diện cho thư mục đó.
    path: String,
    shown: String,
    requests: Option<usize>,
    /// Mili giây từ 1970.
    #[ts(type = "number | null")]
    modified: Option<u64>,
}

/// File dữ liệu lớn hơn mức này thì không đọc.
const LARGEST: u64 = 32 * 1024 * 1024;

pub(super) async fn find(ctx: Ctx, params: FindData) -> Result<FoundData, ApiError> {
    let home = ctx.app.home();
    let (home, given) = home.ok_or_else(|| ApiError::refused("the home directory is unknown"))?;
    let found = tokio::task::spawn_blocking(move || {
        let system = System::current(home, given);
        search(&system, params.app, params.look)
    });
    Ok(found.await?)
}

fn search(system: &System, app: OtherApp, look: bool) -> FoundData {
    let roots = system.roots(app);
    let searched = roots.iter().map(|root| system.shown(root)).collect();
    if !look {
        return FoundData {
            searched,
            places: vec![],
        };
    }
    let places = match app {
        OtherApp::Insomnia => roots
            .iter()
            .filter_map(|root| apps::insomnia(system, root))
            .collect(),
        OtherApp::ThunderClient => roots
            .iter()
            .cloned()
            .chain(system.moved_thunder())
            .collect::<BTreeSet<_>>()
            .iter()
            .filter_map(|root| apps::thunder(system, root))
            .collect(),
        OtherApp::Bruno => roots
            .iter()
            .flat_map(|root| apps::bruno(system, root))
            .collect(),
    };
    FoundData { searched, places }
}

#[cfg(test)]
mod tests;
