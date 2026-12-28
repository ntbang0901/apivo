//! The `s1post send` command.
//!
//! The body goes to stdout and everything else to stderr, so piping passes on only the body.

mod auth;
mod request;
mod saved;

use std::{
    io::{self, IsTerminal},
    mem,
    path::{Path, PathBuf},
    slice,
    sync::{Arc, Mutex, PoisonError},
    time::{Instant, SystemTime},
};

use anyhow::{Context, Result};
use s1post_core::{Exchange, Response, Scope, Scopes};
use s1post_runner::{
    Event, ItemOutcome, ItemReport, Listener, RunOptions, SavedRequests, Selection, Source,
};

use crate::{
    answers,
    args::SendArgs,
    body::decode,
    broken::answer,
    dataset,
    ledger::Ledger,
    load, network,
    output::{self, Access, Place, print},
    pretty,
    report::{RunRecord, files, har, record, terminal::Terminal},
    saved::{Neighbours, Shared},
    setup::{Everyone, Setup},
    text::{Style, clean, size},
};

/// Returns the exit code. An HTTP status outside 2xx and 3xx fails, as with `postman request`.
pub async fn send(mut args: SendArgs) -> Result<u8> {
    let saved = saved::find(&mut args)?;
    let uses_app_cookies = args.network.cookie_jar.is_none() && !args.network.no_cookies;
    let kept_cookies = match &saved {
        Some(saved) => {
            saved.confirm(args.yes).await?;
            match uses_app_cookies {
                true => saved.cookies()?,
                false => None,
            }
        }
        None => None,
    };
    let (kept_cookies, read_cookies) = kept_cookies.unzip();
    let mut setup = Setup::new(
        &args.variables,
        &args.network,
        args.display.show_secrets,
        request::files(&args).map(Path::to_owned).collect(),
        kept_cookies,
    )
    .await?;
    let (collection, selection) = match &saved {
        Some(saved) => {
            let typed = mem::take(&mut setup.environment);
            setup.environment = load::merge([saved.environment.clone(), typed]);
            // Flatten takes the name of the inner type, which are unnamed flags.
            setup.environment.id.clone_from(&saved.environment.id);
            let name = &saved.environment.name;
            setup.environment.name = name.clone().or(setup.environment.name.take());
            let typed = mem::take(&mut setup.globals);
            setup.globals = load::merge([saved.globals.clone(), typed]);
            let collection = saved.collection(&args, io::stdin().lock())?;
            (collection, Selection::Only(vec![saved.target.clone()]))
        }
        None => (request::build(&args, io::stdin().lock())?, Selection::All),
    };
    let mut inputs = args.inputs();
    inputs.extend(request::files(&args));
    output::check(&places(&args), &inputs)?;

    let before = Scopes {
        environment: setup.environment,
        globals: setup.globals,
        collection: Scope {
            id: saved.is_some().then(|| collection.id.clone()).flatten(),
            values: collection.variables.clone(),
            ..Scope::default()
        },
        ..Scopes::default()
    };
    let masks = setup.masks;
    masks.learn_collection(&collection);
    masks.learn(&before);
    let asked = RunOptions {
        environment: before.environment.clone(),
        globals: before.globals.clone(),
        selection: selection.clone(),
        ..RunOptions::default()
    };
    let questions = s1post_runner::questions(&collection, &asked, &setup.files)?;
    let given = &args.variables.answer;
    let preview = args.network.dry_run;
    let answers = answers::collect(&questions, given, preview, &masks).await?;
    let style = Style::choose(&args.display, io::stderr().is_terminal());
    let attempts = Arc::new(Attempts {
        screen: Terminal::new(Box::new(io::stderr()), style, args.verbose, masks.clone()),
        events: Mutex::default(),
    });
    let warn = || {
        for text in masks.take_warnings() {
            attempts.screen.warning(&text);
        }
    };
    warn();
    for name in answers::unused(&questions, given) {
        let text = format!("--answer {name}: no request asks for this");
        attempts.screen.warning(&text);
    }
    if let Some(name) = saved.as_ref().and_then(|saved| saved.implied.as_ref()) {
        attempts.screen.warning(&format!(
            "using environment \"{name}\", the one selected in the app"
        ));
    }
    let scripted = dataset::for_scripts(dataset::ForScripts {
        files: &args.variables.dataset,
        near: args.network.working_dir.as_deref(),
        near_first: false,
        allow_outside_files: args.network.allow_outside_files,
        named: setup.named,
        shelf: &setup.shelf,
    })?;
    // A saved request can send other requests, as when running in the app.
    let neighbours = saved.as_ref().map(|saved| {
        let shared = Arc::new(Shared {
            runner: setup.runner.clone(),
            masks: masks.clone(),
            screen: None,
            vault: setup.vault.clone(),
            answers: answers.clone(),
            limits: network::limits(&args.network, None),
            settings: network::settings(&args.network),
            ignore_saved_proxy: network::picks_proxy(&args.network),
            datasets: scripted.datasets.clone(),
            names: scripted.names.clone(),
            latest: Mutex::default(),
        });
        let variables = (before.environment.clone(), before.globals.clone());
        (
            Neighbours::new(shared.clone(), saved.space.clone(), variables),
            shared,
        )
    });
    let ledger = Arc::new(Ledger::new(true));
    let mut listeners: Vec<Arc<dyn Listener>> = vec![Arc::new(masks.clone()), ledger.clone()];
    if let Some((_, shared)) = &neighbours {
        listeners.push(shared.clone());
    }
    if !args.json {
        listeners.push(attempts.clone());
    }
    let options = RunOptions {
        environment: before.environment.clone(),
        globals: before.globals.clone(),
        selection,
        saved_requests: neighbours
            .map(|(neighbours, _)| Arc::new(neighbours) as Arc<dyn SavedRequests>),
        limits: network::limits(&args.network, None),
        settings: network::settings(&args.network),
        ignore_saved_proxy: network::picks_proxy(&args.network),
        require_variables: args.variables.require_variables,
        retry: network::retry(&args.network, true),
        preview: args.network.dry_run,
        vault: Some(setup.vault),
        datasets: Some(scripted.datasets),
        names: scripted.names,
        answers,
        ..RunOptions::default()
    };
    let started_at = SystemTime::now();
    let timer = Instant::now();
    let listener = Arc::new(Everyone(listeners));
    let outcome = setup.runner.run(&collection, options, listener).await?;
    if let Some(saved) = &saved
        && !args.network.dry_run
    {
        let mut after = outcome.scopes.clone();
        // Globals from a file given with -g are not written back to the workspace.
        if args.variables.globals.is_some() {
            after.globals = before.globals.clone();
        }
        let jar =
            uses_app_cookies.then(|| (&*setup.jar, read_cookies.as_deref().unwrap_or_default()));
        saved.keep(&before, &after, jar)?;
    }
    let run = RunRecord {
        collection,
        scopes: outcome.scopes,
        started_at,
        elapsed: timer.elapsed(),
        iterations: 1,
        requests: 1,
        end: Some(outcome.end),
        results: ledger.take(),
    };
    let record = run
        .results
        .items
        .last()
        .context("the request did not finish")?;

    let answer = answer(&record.report);
    let status = answer.as_ref().map(|answer| answer.response().status);
    let refused = status.is_some_and(|status| !(200..400).contains(&status));

    let screen = &attempts.screen;
    let shown = if args.json {
        let mut view = record::item(record, &masks, None);
        if refused {
            view["result"] = "failed".into();
        }
        print(format!("{view}\n").as_bytes())
    } else if let ItemOutcome::Preview { .. } = record.report.outcome {
        attempts.take().iter().for_each(|event| screen.on(event));
        let style = Style::choose(&args.display, io::stdout().is_terminal());
        let page = Terminal::new(Box::new(io::stdout()), style, false, masks.clone());
        page.finished(&record.report);
        Ok(())
    } else {
        let events = attempts.take();
        show(&args, screen, &events, &record.report, answer.as_deref())
    };
    let save = |path: &Path, access: Access, content: &[u8]| -> Result<()> {
        output::save(path, access, content)?;
        let bytes = size(content.len() as u64);
        screen.print(&format!("Wrote {} ({bytes})", path.display()));
        Ok(())
    };
    let mut done = vec![shown];
    if let (Some(path), Some(exchange)) = (&args.output, &answer) {
        done.push(save(path, Access::Shared, &exchange.response().body));
    }
    if let Some(path) = &args.har {
        let har = har::write(slice::from_ref(&run), &masks).to_string();
        done.push(save(path, files::access(&masks), har.as_bytes()));
    }
    if let Some(path) = &args.network.export_cookie_jar {
        let jar = format!("{:#}\n", setup.jar.to_json());
        done.push(save(path, Access::Private, jar.as_bytes()));
    }
    warn();
    // One failed write must not lose the others, above all the cookies of the session just signed in.
    done.into_iter().collect::<Result<()>>()?;
    Ok(u8::from(refused || !run.passed()))
}

/// Every file this command will write.
fn places(args: &SendArgs) -> Vec<Place<'_>> {
    let jar = args.network.cookie_jar.iter();
    let all = [
        ("--output", &args.output, vec![]),
        ("--har", &args.har, vec![]),
        (
            "--export-cookie-jar",
            &args.network.export_cookie_jar,
            jar.map(PathBuf::as_path).collect(),
        ),
    ];
    let given = all.into_iter().filter_map(|(name, path, may_replace)| {
        Some(Place {
            name: name.to_owned(),
            path: path.clone()?,
            is_ours: false,
            may_replace,
        })
    });
    given.collect()
}

/// Holds the events of the current attempt. A failed attempt prints as soon as it is known there will be a
/// retry; the last one is left to [`show`], since its body goes elsewhere.
struct Attempts {
    screen: Terminal,
    events: Mutex<Vec<Event>>,
}

impl Attempts {
    fn take(&self) -> Vec<Event> {
        mem::take(&mut self.events.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Listener for Attempts {
    fn on(&self, event: &Event) {
        match event {
            Event::ItemStarted { attempt: 2.., .. } => self.screen.on(event),
            Event::ItemRetried(_) => {
                self.take().iter().for_each(|event| self.screen.on(event));
                self.screen.on(event);
            }
            Event::Warning { .. }
            | Event::Traffic { .. }
            | Event::Console { .. }
            | Event::Query { .. }
            | Event::Test { .. } => {
                let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
                events.push(event.clone());
            }
            _ => {}
        }
    }
}

fn show(
    args: &SendArgs,
    screen: &Terminal,
    events: &[Event],
    report: &ItemReport,
    answer: Option<&Exchange>,
) -> Result<()> {
    let on_terminal = io::stdout().is_terminal();
    for event in events {
        match event {
            Event::Warning { .. } => screen.on(event),
            Event::Traffic { source, result, .. } if args.verbose => {
                screen.traffic(*source, result, *source == Source::Request);
            }
            _ => {}
        }
    }
    if let Some(exchange) = answer {
        let response = exchange.response();
        let with_head = on_terminal && !args.body_only;
        // When piped into another program only this line says the server refused.
        if !args.body_only && !args.verbose {
            screen.status_line(exchange);
        }
        if with_head && !args.verbose {
            screen.headers(response);
        }
        if args.output.is_none() && !response.body.is_empty() {
            if with_head {
                screen.print("");
            }
            if on_terminal {
                body(args, screen, response)?;
            } else {
                print(&response.body)?;
            }
        }
    }
    for event in events {
        if let Event::Console { .. } | Event::Query { .. } | Event::Test { .. } = event {
            screen.on(event);
        }
    }
    screen.finished(report);
    Ok(())
}

/// Prints the body for people.
fn body(args: &SendArgs, screen: &Terminal, response: &Response) -> Result<()> {
    let Some(text) = decode(&response.body, response.headers.get("Content-Type")) else {
        let bytes = size(response.body.len() as u64);
        screen.print(&format!("(binary data, {bytes}). Add -o FILE to save it"));
        return Ok(());
    };
    let text = clean(&text);
    let laid_out = pretty::json(&text, Style::choose(&args.display, true));
    let text = laid_out.as_deref().unwrap_or(&text);
    print(format!("{}\n", text.strip_suffix('\n').unwrap_or(text)).as_bytes())
}
