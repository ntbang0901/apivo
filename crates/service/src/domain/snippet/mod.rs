//! Writes the composed request as code in a language.
//!
//! The engine itself builds the request, so the code sends exactly what the app sends. Secrets
//! never get there: before building, each value becomes a placeholder, turned into `{{name}}`
//! afterwards. Masking after building is not enough, since base64 or signatures transform secrets.

mod body;
mod build;
mod login;
mod marks;
mod redact;
mod stage;

use apivo_exchange::{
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
pub(crate) use redact::is_sensitive;
use stage::Stage;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("snippet.targets", list),
        Route::new("snippet.create", create),
    ]
}

/// A language with its library.
#[derive(Serialize, TS)]
struct SnippetTarget {
    id: &'static str,
    language: &'static str,
    library: &'static str,
    /// The editor's highlighter name.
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
    /// Replace variables with values. Off leaves every `{{variable}}`.
    resolve: bool,
    /// Allow secret values in the code.
    secrets: bool,
}

#[derive(Default, Serialize, TS)]
struct SnippetView {
    code: String,
    notes: Vec<SnippetNote>,
    /// The request has no address so `code` is empty.
    blank: bool,
}

/// Where the code differs from the request, or still lacks something to run.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum SnippetNote {
    /// Part of the request is wrong, and the code has only the rest.
    Problem {
        text: String,
    },
    /// Variables without a value.
    Missing {
        names: Vec<String>,
    },
    /// Secret variables left as names.
    Secrets {
        names: Vec<String>,
    },
    /// Sensitive values typed in the request, replaced with `****`.
    Masked,
    /// Auth computed from a secret, so masked.
    LoginMasked {
        login: String,
    },
    /// Auth that cannot be computed while variables lack values.
    LoginUnfilled {
        login: String,
    },
    /// The library cannot do this auth type.
    LoginUnsupported {
        login: String,
    },
    /// The token exists only at send time, so the code has `****` in its place.
    LoginFetched {
        login: String,
    },
    /// The signature is valid only briefly.
    LoginExpires {
        login: String,
    },
    /// Pre-request scripts are not in the code.
    Scripts,
    /// Cookies the app sends from the jar, not in the code.
    Cookies {
        names: Vec<String>,
    },
    /// Files stored in the request that must be saved to disk first.
    Embedded {
        names: Vec<String>,
    },
    /// Fields with no file, where the code writes a placeholder path. Empty then means the whole
    /// body.
    Unchosen {
        names: Vec<String>,
    },
    /// File paths in the code are relative to this directory.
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
    // Taken before masking, since afterwards no value is left to recognise.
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
    // A web page or command that cannot send files has no paths in its code either.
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
