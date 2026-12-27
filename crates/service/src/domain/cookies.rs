//! Kho cookie của workspace: xem, sửa tay, đưa vào và lấy ra.
//!
//! Mọi thay đổi đi qua đúng kho mà các lần gửi đang dùng, từng cookie một, nên response tới trong
//! lúc người dùng đang sửa không làm mất cookie nào của bên nào.

mod gate;
mod netscape;
mod paste;
mod view;

use std::path::{Path, PathBuf};

use s1post_cookies::Jar;
use s1post_local::now;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};
pub(crate) use gate::{CookieReplies, RunCookieGate, follow_edit};
use view::{CookieDraft, CookieField, CookieProblem, CookieView};

pub(crate) fn routes() -> Vec<Route> {
    let mut routes = gate::routes();
    routes.extend([
        Route::new("cookies.list", list),
        Route::new("cookies.put", put),
        Route::new("cookies.remove", remove),
        Route::new("cookies.restore", restore),
        Route::new("cookies.paste", paste),
        Route::new("cookies.import", import),
        Route::new("cookies.export", export),
    ]);
    routes
}

/// Giây từ 1970, đơn vị của kho cookie.
fn clock() -> i64 {
    now() / 1000
}

/// Kể cả cookie vừa hết hạn mà kho chưa dọn, để người dùng hiểu vì sao nó không được gửi nữa.
fn everything(jar: &Jar) -> Vec<CookieView> {
    jar.all_at(i64::MIN).into_iter().map(Into::into).collect()
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<CookieView>, ApiError> {
    Ok(everything(ctx.space()?.cookies(&ctx.app)?))
}

/// Kho cookie phân biệt các cookie bằng đúng ba thứ này.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct CookieSlot {
    name: String,
    domain: String,
    path: String,
}

impl CookieSlot {
    fn holds(&self, cookie: &CookieDraft) -> bool {
        self.name == cookie.name && self.domain == cookie.domain && self.path == cookie.path
    }

    fn of(cookie: &CookieDraft) -> Self {
        Self {
            name: cookie.name.clone(),
            domain: cookie.domain.clone(),
            path: cookie.path.clone(),
        }
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct PutCookie {
    cookie: CookieDraft,
    /// Cookie đang được sửa. Trống là thêm mới.
    replaces: Option<CookieSlot>,
}

/// Trả về chỗ sai để giao diện báo ngay tại ô đó, hoặc `null` khi đã ghi xong.
async fn put(ctx: Ctx, params: PutCookie) -> Result<Option<CookieProblem>, ApiError> {
    let space = ctx.space()?;
    let jar = space.cookies(&ctx.app)?;
    let PutCookie { cookie, replaces } = params;
    let cookie = match cookie.checked(replaces.as_ref().is_some_and(|old| old.name.is_empty())) {
        Ok(cookie) => cookie,
        Err(problem) => return Ok(Some(problem)),
    };
    let trial = Jar::new();
    if let Err(problem) = cookie.put_in(&trial, clock()) {
        return Ok(Some(problem));
    }
    // Kho âm thầm thu hẹp cookie đặt cho IP, `localhost` hay `co.uk` về đúng một tên miền.
    if !cookie.host_only && everything(&trial).iter().all(|kept| kept.cookie.host_only) {
        let domain = &cookie.domain;
        return Ok(Some(CookieProblem::new(
            CookieField::Domain,
            format!(
                "cookie của {domain} chỉ gửi được cho đúng {domain}, không gửi cho tên miền con"
            ),
        )));
    }
    let slot = CookieSlot::of(&cookie);
    if replaces.as_ref() != Some(&slot) {
        let taken = everything(jar)
            .iter()
            .any(|other| slot.holds(&other.cookie) && !other.is_expired(clock()));
        if taken {
            return Ok(Some(CookieProblem::new(
                CookieField::Name,
                "đã có cookie cùng tên ở tên miền và đường dẫn này",
            )));
        }
        if let Some(old) = replaces {
            take_out(jar, &[old]);
        }
    }
    let done = cookie.put_in(jar, clock());
    space.save_cookies(&ctx.app)?;
    Ok(done.err())
}

/// Đặt vào `to` những cookie của `from` mà nó chưa có. Trả về chỗ của chúng để bỏ ra lại được.
pub(crate) fn add_missing(from: &Jar, to: &Jar) -> Vec<CookieSlot> {
    let known: Vec<CookieSlot> = everything(to)
        .iter()
        .map(|view| CookieSlot::of(&view.cookie))
        .collect();
    let mut added = vec![];
    for view in everything(from) {
        let slot = CookieSlot::of(&view.cookie);
        // Cookie đã hết hạn thì kho không nhận, cũng không cần mang theo.
        if !known.contains(&slot) && view.cookie.put_in(to, clock()).is_ok() {
            added.push(slot);
        }
    }
    added
}

pub(crate) fn drop_slots(jar: &Jar, slots: &[CookieSlot]) {
    take_out(jar, slots);
}

fn take_out(jar: &Jar, slots: &[CookieSlot]) -> Vec<CookieView> {
    let mut removed = vec![];
    for found in everything(jar) {
        if slots.iter().any(|slot| slot.holds(&found.cookie)) {
            found.cookie.take_from(jar);
            removed.push(found);
        }
    }
    removed
}

#[derive(Deserialize, TS)]
struct RemoveCookies {
    slots: Vec<CookieSlot>,
}

/// Trả về những cookie đã xóa, để hoàn tác bằng `cookies.restore`.
async fn remove(ctx: Ctx, params: RemoveCookies) -> Result<Vec<CookieView>, ApiError> {
    let space = ctx.space()?;
    let jar = space.cookies(&ctx.app)?;
    let removed = take_out(jar, &params.slots);
    space.save_cookies(&ctx.app)?;
    Ok(removed)
}

#[derive(Deserialize, TS)]
struct RestoreCookies {
    /// Bỏ những cookie này trước, dùng khi hoàn tác một lần thêm.
    remove: Vec<CookieSlot>,
    cookies: Vec<CookieView>,
}

async fn restore(ctx: Ctx, params: RestoreCookies) -> Result<(), ApiError> {
    let space = ctx.space()?;
    let jar = space.cookies(&ctx.app)?;
    take_out(jar, &params.remove);
    for old in params.cookies {
        // Lấy lúc tạo làm mốc để cookie về lại y như cũ, kể cả khi nó đã hết hạn.
        let _ = old.cookie.put_in(jar, old.created / 1000);
    }
    space.save_cookies(&ctx.app)
}

/// Kết quả của một lần thêm nhiều cookie, đủ để hoàn tác.
#[derive(Debug, Default, Serialize, TS)]
struct AddedCookies {
    added: Vec<CookieSlot>,
    /// Bản cũ của những cookie bị ghi đè.
    replaced: Vec<CookieView>,
    skipped: Vec<SkippedLine>,
}

/// Một dòng không dùng được.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
struct SkippedLine {
    line: usize,
    reason: String,
}

fn add(jar: &Jar, cookies: Vec<CookieDraft>) -> AddedCookies {
    let added: Vec<CookieSlot> = cookies.iter().map(CookieSlot::of).collect();
    let old = everything(jar).into_iter();
    let replaced = old
        .filter(|old| added.iter().any(|slot| slot.holds(&old.cookie)))
        .collect();
    for cookie in cookies {
        let _ = cookie.put_in(jar, clock());
    }
    AddedCookies {
        added,
        replaced,
        skipped: vec![],
    }
}

#[derive(Deserialize, TS)]
struct PasteCookies {
    /// Nội dung header `Cookie`, hoặc một hay nhiều dòng `Set-Cookie`.
    text: String,
    /// Dùng cho những cookie không tự ghi tên miền.
    domain: String,
}

#[derive(Serialize, TS)]
struct PastedCookies {
    /// Có chỗ sai thì chưa thêm gì cả.
    problem: Option<CookieProblem>,
    done: Option<AddedCookies>,
}

async fn paste(ctx: Ctx, params: PasteCookies) -> Result<PastedCookies, ApiError> {
    let space = ctx.space()?;
    let jar = space.cookies(&ctx.app)?;
    Ok(match paste::read(&params.text, &params.domain, clock()) {
        Ok(cookies) => {
            let done = add(jar, cookies);
            space.save_cookies(&ctx.app)?;
            PastedCookies {
                problem: None,
                done: Some(done),
            }
        }
        Err(problem) => PastedCookies {
            problem: Some(problem),
            done: None,
        },
    })
}

#[derive(Deserialize, TS)]
struct CookieFile {
    path: PathBuf,
}

/// Đọc `cookies.txt` của trình duyệt, curl hay wget. Dòng hỏng bị bỏ qua và được kể lại.
async fn import(ctx: Ctx, params: CookieFile) -> Result<AddedCookies, ApiError> {
    let space = ctx.space()?;
    let jar = space.cookies(&ctx.app)?;
    let shown = params.path.display();
    let bytes = tokio::fs::read(&params.path)
        .await
        .map_err(|error| ApiError::refused(format!("không đọc được {shown}: {error}")))?;
    let text = String::from_utf8(bytes).map_err(|_| {
        ApiError::refused(format!("{shown} không phải file chữ, nên không đọc được"))
    })?;
    let (cookies, skipped) = netscape::read(&text, clock());
    if cookies.is_empty() {
        return Err(ApiError::refused(match skipped.first() {
            Some(first) => format!(
                "không có cookie nào dùng được; dòng {}: {}",
                first.line, first.reason
            ),
            None => "file này không có cookie nào".into(),
        }));
    }
    let done = add(jar, cookies);
    space.save_cookies(&ctx.app)?;
    Ok(AddedCookies { skipped, ..done })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ExportCookies {
    path: PathBuf,
    /// Trống là mọi tên miền.
    domain: Option<String>,
}

/// Trả về số cookie đã ghi.
async fn export(ctx: Ctx, params: ExportCookies) -> Result<usize, ApiError> {
    let wanted = |cookie: &CookieView| {
        let domain = params.domain.as_ref();
        domain.is_none_or(|domain| *domain == cookie.cookie.domain) && !cookie.is_expired(clock())
    };
    let mut cookies = everything(ctx.space()?.cookies(&ctx.app)?);
    cookies.retain(wanted);
    let text = netscape::write(&cookies);
    let path = params.path.clone();
    tokio::task::spawn_blocking(move || write_private(&path, &text))
        .await?
        .map_err(|error| {
            ApiError::refused(format!("không ghi được {}: {error}", params.path.display()))
        })?;
    Ok(cookies.len())
}

/// Có cookie này là vào được tài khoản, nên người dùng khác trên máy không được đọc file.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // Quyền ở trên chỉ có tác dụng khi file chưa có từ trước.
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(text.as_bytes())
}
