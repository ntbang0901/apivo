//! User-written patterns: save, delete and try before enabling.

use s1post_scan::{CustomPattern, PATTERNS_KEY, PatternProblem, mask_match};
use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use super::{run, spots::units};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx, route::Nothing};

/// More would run too many expressions on every save.
const MOST: usize = 50;
/// Masked samples shown per workspace when trying.
const EXAMPLES: usize = 5;

fn refuse(problem: PatternProblem) -> ApiError {
    let at = match problem {
        PatternProblem::Syntax(_, at) => Some(json!({ "at": at })),
        PatternProblem::TooBroad | PatternProblem::Slow => None,
    };
    ApiError {
        detail: at,
        ..ApiError::invalid(problem.to_string())
    }
}

fn save(ctx: &Ctx, patterns: &[CustomPattern]) -> Result<(), ApiError> {
    let value = serde_json::to_value(patterns)
        .map_err(|error| ApiError::internal(format!("could not save the pattern list: {error}")))?;
    ctx.db().set_state("", PATTERNS_KEY, Some(&value))?;
    ctx.app.emit(None, AppEvent::ScanChanged);
    Ok(())
}

/// Key types the app recognises out of the box.
pub(super) async fn kinds(_: Ctx, _: Nothing) -> Result<Vec<&'static str>, ApiError> {
    Ok(s1post_scan::kinds())
}

pub(super) async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<CustomPattern>, ApiError> {
    ctx.custom_patterns()
}

#[derive(Deserialize, TS)]
pub(super) struct SavePattern {
    pattern: CustomPattern,
}

/// A pattern without an ID is new.
pub(super) async fn add(ctx: Ctx, params: SavePattern) -> Result<Vec<CustomPattern>, ApiError> {
    let mut pattern = params.pattern;
    pattern.name = pattern.name.trim().to_owned();
    if pattern.name.is_empty() {
        return Err(ApiError::invalid(
            "the pattern needs a name saying what it finds",
        ));
    }
    pattern.check().map_err(refuse)?;
    let mut patterns = ctx.custom_patterns()?;
    if pattern.id.is_empty() {
        if patterns.len() >= MOST {
            return Err(ApiError::refused(format!(
                "there are already {MOST} patterns. Delete some before adding more"
            )));
        }
        pattern.id = s1post_scan::new_salt();
        patterns.push(pattern);
    } else {
        let old = patterns.iter_mut().find(|old| old.id == pattern.id);
        *old.ok_or_else(|| ApiError::new(ErrorCode::NotFound, "this pattern no longer exists"))? =
            pattern;
    }
    save(&ctx, &patterns)?;
    Ok(patterns)
}

#[derive(Deserialize, TS)]
pub(super) struct PatternId {
    id: String,
}

pub(super) async fn remove(ctx: Ctx, params: PatternId) -> Result<Vec<CustomPattern>, ApiError> {
    let mut patterns = ctx.custom_patterns()?;
    patterns.retain(|pattern| pattern.id != params.id);
    save(&ctx, &patterns)?;
    Ok(patterns)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct TryPattern {
    pattern: CustomPattern,
    /// Text the user pasted to try.
    sample: Option<String>,
    /// Directories of workspaces to try scanning.
    roots: Option<Vec<String>>,
}

#[derive(Serialize, TS)]
pub(super) struct SampleMatch {
    /// Position in UTF-16 units.
    from: u32,
    to: u32,
}

#[derive(Serialize, TS)]
pub(super) struct TriedWorkspace {
    name: String,
    /// Number of matches.
    count: u32,
    /// Some matches, masked.
    examples: Vec<String>,
    /// Why it could not be tried.
    problem: Option<String>,
}

#[derive(Serialize, TS)]
pub(super) struct PatternTrial {
    matches: Vec<SampleMatch>,
    workspaces: Vec<TriedWorkspace>,
}

/// Runs the pattern on the sample text and chosen workspaces. Saves and writes nothing.
pub(super) async fn check(ctx: Ctx, params: TryPattern) -> Result<PatternTrial, ApiError> {
    let pattern = params.pattern;
    pattern.check().map_err(refuse)?;
    let sample = params.sample.unwrap_or_default();
    let matches = pattern
        .matches(&sample)
        .map_err(refuse)?
        .into_iter()
        .map(|range| SampleMatch {
            from: units(&sample[..range.start]),
            to: units(&sample[..range.end]),
        })
        .collect();
    let mut workspaces = vec![];
    for root in params.roots.unwrap_or_default() {
        let tried = match run::strings(&ctx, root.clone()).await {
            Ok((name, texts)) => {
                let pattern = pattern.clone();
                tokio::task::spawn_blocking(move || tally(name, &pattern, &texts)).await?
            }
            Err(error) => TriedWorkspace {
                name: root,
                count: 0,
                examples: vec![],
                problem: Some(error.message),
            },
        };
        workspaces.push(tried);
    }
    Ok(PatternTrial {
        matches,
        workspaces,
    })
}

fn tally(name: String, pattern: &CustomPattern, texts: &[String]) -> TriedWorkspace {
    let mut tried = TriedWorkspace {
        name,
        count: 0,
        examples: vec![],
        problem: None,
    };
    for text in texts {
        for range in pattern.matches(text).unwrap_or_default() {
            tried.count += 1;
            let masked = mask_match(&text[range]);
            if tried.examples.len() < EXAMPLES && !tried.examples.contains(&masked) {
                tried.examples.push(masked);
            }
        }
    }
    tried
}
