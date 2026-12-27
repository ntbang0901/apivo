//! `s1post import`: đọc như app, xem trước được, ghi thẳng vào workspace.

mod choose;
mod desk;
mod report;

use std::{
    io::{self, IsTerminal},
    path::Path,
    sync::Arc,
};

use anyhow::{Context, Result};
use s1post_http::{ClientConfig, ProxyConfig};
use s1post_shared::import::{
    Stop, environment_variables,
    gather::{self, ImportSource},
    plan::Plan,
    web::Downloader,
    writer::Writer,
};
use s1post_store::Kind;

use self::desk::Desk;
use super::{find, out::Out, space::Space};
use crate::{
    args::ImportArgs,
    fail::{Code, Fail},
    vault,
};

pub async fn run(args: &ImportArgs, space: &mut Space, out: &Out) -> Result<u8> {
    let place = match &args.into {
        Some(key) => {
            let kinds = [Kind::Collection, Kind::Folder];
            let entry = find::item(&space.files, key, &kinds, "collection hay folder")?;
            Some(entry.id.clone())
        }
        None => None,
    };
    let plan = read(args, space).await?;
    if args.dry_run {
        return report::preview(args, space, &plan, out);
    }
    let choices = choose::all(&plan, &space.files, place.as_deref(), args.replace);
    if choices.is_empty() {
        return Err(nothing(&plan).into());
    }
    let data = vault::data_dir()?;
    let workspace = match space.db()? {
        Some(db) => space.local_id(db)?.to_owned(),
        None => space.files.manifest().id.clone(),
    };
    let bin = s1post_shared::trash::folder(&data, &workspace);
    let mut desk = Desk::new(space, bin, args.skip_secrets);
    let mut writer = Writer::new(&mut desk);
    let written = writer.write(&plan, &choices);
    let done = writer.done;
    if let Err(error) = written {
        let reverted = desk.revert();
        let mut message = error.to_string();
        if let Err(again) = reverted {
            message += &format!(". Không gỡ lại được phần đã ghi: {again}");
        }
        if !args.skip_secrets && space.db()?.is_none() {
            message += ". Hoặc thêm --skip-secrets để nhập mà không cất giá trị bí mật";
        }
        return Err(Fail::new(Code::Refused, message).into());
    }
    let skipped = std::mem::take(&mut desk.skipped);
    report::done(args, space, &plan, &done, &skipped, out)
}

async fn read(args: &ImportArgs, space: &Space) -> Result<Plan> {
    let sources = sources(&args.sources)?;
    let config = ClientConfig {
        extra_ca: args.ssl_extra_ca_certs.clone(),
        proxy: ProxyConfig {
            from_environment: true,
            ..ProxyConfig::default()
        },
        ..ClientConfig::default()
    };
    let connect = || Ok(Downloader::new(config.clone(), !args.insecure));
    let stop = Arc::new(Stop::default());
    let found = gather::gather(&connect, sources, &stop).await?;
    let names = environment_variables(&space.files);
    let plan = Plan::read(String::new(), names, found, None, &stop)?;
    choose::read_as(plan, args.format.as_deref(), &args.option)
}

fn sources(typed: &[String]) -> Result<Vec<ImportSource>> {
    if typed.iter().filter(|one| *one == "-").count() > 1 {
        return Err(Fail::usage("chỉ một nguồn đọc được từ stdin").into());
    }
    let source = |one: &String| {
        if one == "-" {
            if io::stdin().is_terminal() {
                return Err(
                    Fail::usage("\"-\" đọc từ stdin, hãy nối ống hoặc ghi tên file").into(),
                );
            }
            let text = io::read_to_string(io::stdin()).context("không đọc được stdin")?;
            return Ok(text_source(text));
        }
        let looks_remote = one.contains("://") || one.starts_with("git@");
        Ok(match Path::new(one).exists() || !looks_remote {
            true => ImportSource::Path { path: one.clone() },
            false => text_source(one.clone()),
        })
    };
    typed.iter().map(source).collect()
}

fn text_source(text: String) -> ImportSource {
    ImportSource::Text {
        text,
        branch: None,
        folder: None,
    }
}

/// Không còn gì để ghi: nói vì sao từng nguồn không dùng được.
fn nothing(plan: &Plan) -> Fail {
    let reasons: Vec<String> = plan
        .rows
        .iter()
        .filter_map(|row| {
            let error = row.outcome.as_ref().err()?;
            Some(format!("{}{error}", report::prefix(&row.name)))
        })
        .collect();
    let reason = match reasons.is_empty() {
        true => "không thấy file nào đọc được".to_owned(),
        false => reasons.join("\n"),
    };
    Fail::new(Code::Failed, format!("không nhập được gì. {reason}"))
}
