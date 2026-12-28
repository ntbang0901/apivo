//! Viết request đang soạn thành code của một ngôn ngữ.
//!
//! Request được dựng bằng chính engine nên code gửi đúng thứ app gửi. Bí mật thì không vào tới đó:
//! trước khi dựng, giá trị của nó được đổi thành một mã tạm, dựng xong mã mới đổi lại thành chữ
//! `{{tên}}`. Che sau khi dựng thì không đủ, vì base64 hay chữ ký đã làm bí mật đổi dạng.

mod body;
mod build;
mod login;
mod marks;
mod redact;
mod stage;

use s1post_exchange::{
    OptionSpec,
    snippet::{Gap, Target, target, targets},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::request::Compose;
use crate::{
    ApiError,
    ctx::Ctx,
    route::{Nothing, Route},
};
use build::build;
use marks::{Marks, Why};
use redact::Cleaner;
use stage::Stage;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("snippet.targets", list),
        Route::new("snippet.create", create),
    ]
}

/// Một ngôn ngữ cùng thư viện của nó.
#[derive(Serialize, TS)]
struct SnippetTarget {
    id: &'static str,
    language: &'static str,
    library: &'static str,
    /// Tên bộ tô màu của khung soạn.
    highlight: &'static str,
    options: &'static [OptionSpec],
}

async fn list(_: Ctx, _: Nothing) -> Result<Vec<SnippetTarget>, ApiError> {
    let info = |target: &&'static Target| SnippetTarget {
        id: target.id,
        language: target.language,
        library: target.library,
        highlight: target.highlight,
        options: target.options,
    };
    Ok(targets().iter().map(info).collect())
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct SnippetParams {
    request: Compose,
    target: String,
    options: Option<Map<String, Value>>,
    /// Thay biến bằng giá trị. Tắt thì mọi `{{biến}}` để nguyên.
    resolve: bool,
    /// Cho giá trị bí mật vào code.
    secrets: bool,
}

#[derive(Default, Serialize, TS)]
struct SnippetView {
    code: String,
    notes: Vec<SnippetNote>,
    /// Request chưa có địa chỉ nên `code` trống.
    blank: bool,
}

/// Chỗ code khác với request, hoặc còn thiếu gì đó mới chạy được.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum SnippetNote {
    /// Một phần của request sai, code chỉ có phần còn lại.
    Problem {
        text: String,
    },
    /// Các biến chưa có giá trị.
    Missing {
        names: Vec<String>,
    },
    /// Các biến bí mật còn để tên.
    Secrets {
        names: Vec<String>,
    },
    /// Giá trị nhạy cảm gõ thẳng trong request, đã đổi thành `****`.
    Masked,
    /// Phần xác thực tính từ bí mật nên bị che.
    LoginMasked {
        login: String,
    },
    /// Phần xác thực chưa tính được vì còn biến chưa có giá trị.
    LoginUnfilled {
        login: String,
    },
    /// Thư viện không làm được kiểu xác thực này.
    LoginUnsupported {
        login: String,
    },
    /// Token chỉ có lúc gửi, nên code để `****` ở chỗ của nó.
    LoginFetched {
        login: String,
    },
    /// Chữ ký chỉ dùng được một lúc.
    LoginExpires {
        login: String,
    },
    /// Script chạy trước khi gửi không có trong code.
    Scripts,
    /// Cookie app tự gửi kèm từ kho cookie, không có trong code.
    Cookies {
        names: Vec<String>,
    },
    /// Các file nằm ngay trong request, phải lưu ra máy trước.
    Embedded {
        names: Vec<String>,
    },
    /// Các ô chưa chọn file nên code ghi một đường dẫn tạm. Trống khi đó là cả body.
    Unchosen {
        names: Vec<String>,
    },
    /// Đường dẫn file trong code tính từ thư mục này.
    Files {
        folder: String,
    },
    Gap {
        gap: Gap,
    },
}

async fn create(ctx: Ctx, params: SnippetParams) -> Result<SnippetView, ApiError> {
    let target = target(&params.target)
        .ok_or_else(|| ApiError::invalid(format!("there is no language {}", params.target)))?;
    if params.request.doc.url.trim().is_empty() {
        return Ok(SnippetView {
            blank: true,
            ..SnippetView::default()
        });
    }
    let hides = !params.secrets;
    let mut marks = Marks::new();
    let mut stage = Stage::new(&ctx, &params.request).await?;
    // Lấy trước khi che, vì che xong thì không còn giá trị nào để nhận ra.
    let redactor = stage.plan.redactor();
    if hides {
        stage.hide_secrets(&mut marks);
    }
    if !params.resolve {
        stage.keep_variables(&mut marks);
    }
    let mut def = stage.fill(&ctx, &mut marks).await?;
    let (login, login_note) = login::settle(&mut def, target, &mut marks, hides);
    let built = build(&ctx, &mut stage, def, login, &marks).await?;

    let mut cleaner = Cleaner {
        marks: &mut marks,
        redactor: &redactor,
        hides,
        masked: false,
    };
    let request = cleaner.request(built.request);
    let masked = cleaner.masked;
    let problems = built.problems.iter();
    let problems: Vec<_> = problems.map(|text| cleaner.problem(text)).collect();
    let embedded = built.embedded.iter();
    let embedded: Vec<_> = embedded.map(|name| cleaner.text(name)).collect();
    let unchosen = built.unchosen.map(|names| {
        let names = names.iter();
        names.map(|name| cleaner.text(name)).collect::<Vec<_>>()
    });
    let snippet = target.write(&request, &params.options.unwrap_or_default());
    // Trang web hay lệnh không gửi được file thì trong code cũng không có đường dẫn nào.
    let has_paths = !snippet
        .gaps
        .iter()
        .any(|gap| matches!(gap, Gap::PickFile | Gap::FormFiles));

    let mut notes: Vec<_> = problems
        .into_iter()
        .map(|text| SnippetNote::Problem { text })
        .collect();
    let missing = marks.used(Why::Missing);
    if !missing.is_empty() {
        notes.push(SnippetNote::Missing { names: missing });
    }
    let secrets = marks.used(Why::Secret);
    if !secrets.is_empty() {
        notes.push(SnippetNote::Secrets { names: secrets });
    }
    if masked || marks.is_used(Why::Masked) {
        notes.push(SnippetNote::Masked);
    }
    notes.extend(login_note);
    if stage.scripted {
        notes.push(SnippetNote::Scripts);
    }
    if !built.cookies.is_empty() {
        notes.push(SnippetNote::Cookies {
            names: built.cookies,
        });
    }
    if !embedded.is_empty() && !snippet.gaps.contains(&Gap::FormFiles) {
        notes.push(SnippetNote::Embedded { names: embedded });
    }
    if has_paths {
        notes.extend(unchosen.map(|names| SnippetNote::Unchosen { names }));
        if body::has_relative_file(&request.body) {
            notes.push(SnippetNote::Files {
                folder: ctx.space()?.root.display().to_string(),
            });
        }
    }
    notes.extend(snippet.gaps.into_iter().map(|gap| SnippetNote::Gap { gap }));
    Ok(SnippetView {
        code: snippet.code,
        notes,
        blank: false,
    })
}
