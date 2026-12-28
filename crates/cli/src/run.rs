//! The `s1post run` command.

use std::{
    io::{self, IsTerminal, Write},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Error, Result, bail};
use s1post_core::{Scope, Scopes};
use s1post_dynamic::expression::Question;
use s1post_runner::{
    Beyond, Listener, Ordered, Outside, Parallel, Rows, RunEnd, RunOptions, SavedRequests,
    Selection, ahead, places, split_key,
};
use time::UtcOffset;

use crate::{
    answers,
    args::{Bail, ReporterKind, RowsEnd, RunArgs},
    clock, dataset,
    export::Exports,
    interrupt::{Interrupt, Interrupts},
    ledger::Ledger,
    masks::Masks,
    mock::ForRun,
    network, output, problem,
    report::{
        RunRecord,
        files::{self, Files},
        terminal::{Terminal, Trim},
    },
    saved::{Neighbours, Shared},
    setup::{Everyone, Setup},
    text::Style,
    workspace::{self, Course},
};

const FAILED: u8 = 1;

struct Job {
    course: Course,
    requests: usize,
}

/// Returns the exit code. An error is one of the command itself, such as an unreadable file.
pub async fn run(mut args: RunArgs, offset: UtcOffset) -> Result<u8> {
    if args.export_collection.is_some() && args.collections.len() > 1 {
        bail!("--export-collection only works when running one collection");
    }
    let courses = workspace::prepare(&mut args)?;
    let mut setup = Setup::new(
        &args.variables,
        &args.network,
        args.display.show_secrets,
        vec![],
        None,
    )
    .await?;
    let mut jobs = vec![];
    for (path, course) in args.collections.iter().zip(courses) {
        let course = match course {
            Some(course) => {
                let own = Scope {
                    values: course.collection.variables.clone(),
                    ..Scope::default()
                };
                let scopes = [&setup.environment, &own, &setup.globals];
                args.notes
                    .extend(workspace::blank_secrets(scopes).iter().map(|name| {
                        format!(
                            "secret variable \"{name}\" has no value, add --env-var {name}=VALUE"
                        )
                    }));
                course
            }
            None => Course {
                collection: setup.loader.collection(path).await?,
                selection: selection(&args),
                together: vec![],
                notes: vec![],
                space: None,
            },
        };
        let places = places(&course.collection, &course.selection)
            .with_context(|| path.display().to_string())?;
        jobs.push(Job {
            requests: places.len(),
            course,
        });
    }
    let mocks = ForRun::start(&args, &setup.loader).await?;
    let rows = match (&args.iteration_data_dataset, &args.iteration_data_view) {
        (Some(dataset), Some(view)) => {
            let asked = dataset::RowsAsked {
                dataset,
                view,
                params: &args.iteration_data_param,
                near: args.network.working_dir.as_deref(),
                allow_outside_files: args.network.allow_outside_files,
            };
            dataset::run_rows(&asked, &setup)?
        }
        _ => match &args.iteration_data {
            Some(path) => setup.loader.rows(path).await?.into(),
            None => Rows::default(),
        },
    };
    let scripted = dataset::for_scripts(dataset::ForScripts {
        files: &args.variables.dataset,
        near: args.network.working_dir.as_deref(),
        near_first: false,
        allow_outside_files: args.network.allow_outside_files,
        named: setup.named.clone(),
        shelf: &setup.shelf,
    })?;
    let beyond = match args.when_rows_end {
        Some(RowsEnd::Loop) => Beyond::Loop,
        Some(RowsEnd::Stop) => Beyond::Stop,
        Some(RowsEnd::Last) | None => Beyond::Last,
    };
    let questions = questions(&jobs, &rows, &setup)?;
    let preview = args.network.dry_run;
    let given = &args.variables.answer;
    let answers = answers::collect(&questions, given, preview, &setup.masks).await?;
    let unused = answers::unused(&questions, given).into_iter();
    let unused: Vec<_> = unused
        .map(|name| format!("--answer {name}: no request asks for this"))
        .collect();
    args.notes.extend(unused);

    let now = clock::for_file_name(SystemTime::now(), offset);
    let stem = format!(
        "{}-{now}",
        files::clean_name(&jobs[0].course.collection.name)
    );
    let mut reports = Files::choose(&args, &stem)?;
    let exports = Exports::choose(&args, &stem);
    let mut places = reports.places(jobs.len());
    places.extend(exports.places());
    output::check(&places, &args.inputs())?;

    let screen = (!args.silent).then(|| Arc::new(screen(&args, &reports, &setup, offset)));
    if let Some(screen) = &screen {
        args.notes.iter().for_each(|note| screen.warning(note));
    }
    let shared = Arc::new(Shared {
        runner: setup.runner.clone(),
        masks: setup.masks.clone(),
        screen: screen.clone().filter(|_| shows_run(&args)),
        vault: setup.vault.clone(),
        answers: answers.clone(),
        limits: network::limits(&args.network, None),
        settings: network::settings(&args.network),
        ignore_saved_proxy: network::picks_proxy(&args.network),
        datasets: scripted.datasets.clone(),
        names: scripted.names.clone(),
        latest: Mutex::default(),
    });
    let mut listeners: Vec<Arc<dyn Listener>> = vec![Arc::new(setup.masks.clone()), shared.clone()];
    if let Some(screen) = screen.clone().filter(|_| shows_run(&args)) {
        listeners.push(screen);
    }
    let lines = reports.lines(&setup.masks)?;
    listeners.extend(lines.iter().map(|lines| lines.clone() as Arc<dyn Listener>));

    let total = args.timeout.filter(|limit| !limit.is_zero());
    let deadline = total.map(|limit| Instant::now() + limit);
    let mut interrupts = Interrupts::listen().context("cannot listen for stop signals")?;
    let mut stopped_by = None;
    let mut broken = None;
    let mut runs: Vec<RunRecord> = vec![];
    let mut waiting = jobs.into_iter();
    for job in waiting.by_ref() {
        let Course {
            collection,
            selection,
            together,
            space,
            ..
        } = job.course;
        let ledger = Arc::new(Ledger::new(reports.needs_records()));
        let mut listeners = listeners.clone();
        listeners.push(ledger.clone());
        let before = Scopes {
            environment: setup.environment.clone(),
            globals: setup.globals.clone(),
            collection: Scope {
                values: collection.variables.clone(),
                ..Scope::default()
            },
            ..Scopes::default()
        };
        setup.masks.learn_collection(&collection);
        setup.masks.learn(&before);
        warn(&setup.masks, screen.as_deref());
        let variables = (before.environment.clone(), before.globals.clone());
        let neighbours = space.map(|space| Neighbours::new(shared.clone(), space, variables));
        let saved_requests = neighbours.clone();
        let saved_requests = saved_requests.map(|all| Arc::new(all) as Arc<dyn SavedRequests>);
        // Still pass a little time once it is up, because 0 means no limit.
        let left = deadline.map(|deadline| {
            let left = deadline.saturating_duration_since(Instant::now());
            left.max(Duration::from_nanos(1))
        });
        let options = RunOptions {
            environment: before.environment.clone(),
            globals: before.globals.clone(),
            selection,
            data: rows.clone(),
            beyond,
            iterations: args.iteration_count,
            delay: args.delay_request,
            limits: network::limits(&args.network, left),
            settings: network::settings(&args.network),
            ignore_saved_proxy: network::picks_proxy(&args.network),
            stop_on_failure: args.bail.contains(&Bail::Failure),
            stop_on_error: args.bail.contains(&Bail::Folder),
            require_variables: args.variables.require_variables,
            retry: network::retry(&args.network, args.retry_on_error_status),
            preview: args.network.dry_run,
            vault: Some(setup.vault.clone()),
            datasets: Some(scripted.datasets.clone()),
            names: scripted.names.clone(),
            answers: answers.clone(),
            saved_requests,
            detours: mocks.detours(&before)?,
            parallel: Parallel {
                threads: args.threads.unwrap_or(1),
                together,
                shared_cookies: args.share_cookies,
            },
            ..RunOptions::default()
        };
        let iterations = rows.laps(args.iteration_count, beyond);
        // Interleaved iterations make the screen and reports unreadable.
        let ordered = Arc::new(Ordered::new(Arc::new(Everyone(listeners)), 0..iterations));
        let started_at = SystemTime::now();
        let timer = Instant::now();
        let outcome = tokio::select! {
            outcome = setup.runner.run(&collection, options, ordered.clone()) => Some(outcome?),
            interrupt = interrupts.next() => {
                stopped_by = Some(interrupt);
                None
            }
        };
        ordered.finish();
        // An unreadable data row has already stopped the run; only the reason is left to report.
        broken = outcome.as_ref().and_then(|outcome| outcome.broken.clone());
        let results = ledger.take();
        let (end, scopes) = match outcome {
            // After a timeout `outcome` lacks what the unfinished request's scripts just set.
            Some(outcome) if outcome.end == RunEnd::TimedOut => {
                let last_seen = results.scopes.clone();
                (Some(outcome.end), last_seen.unwrap_or(outcome.scopes))
            }
            Some(outcome) => (Some(outcome.end), outcome.scopes),
            None => (None, results.scopes.clone().unwrap_or(before)),
        };
        let start = (&setup.environment.clone(), &setup.globals.clone());
        setup.environment = scopes.environment.clone();
        setup.globals = scopes.globals.clone();
        if let Some(neighbours) = neighbours {
            neighbours.keep(start, (&mut setup.environment, &mut setup.globals));
        }
        let run = RunRecord {
            collection,
            scopes,
            started_at,
            elapsed: timer.elapsed(),
            iterations,
            requests: job.requests,
            end,
            results,
        };
        if let Some(screen) = screen.as_ref().filter(|_| shows_run(&args)) {
            screen.summary(&run.results, run.end, run.elapsed);
        }
        lines.iter().for_each(|lines| lines.end(&run));
        runs.push(run);
        if end != Some(RunEnd::Completed) {
            break;
        }
    }
    // Only files are left to write. Another stop request means quit now.
    tokio::spawn(async move {
        loop {
            // Closing a terminal makes both the system and the shell send a signal; that is not impatience.
            match interrupts.next().await {
                Interrupt::Hangup => {}
                interrupt => std::process::exit(interrupt.code().into()),
            }
        }
    });

    let unrun: Vec<_> = waiting.map(|job| job.course.collection.name).collect();
    if let Some(screen) = screen.as_ref().filter(|_| shows_run(&args)) {
        screen.totals(&runs, &unrun);
    }
    // Variables go before reports, because losing a new token breaks the next run too.
    let exported = exports.write(&setup, &runs);
    let mut written = reports.write(&runs, &setup.masks);
    written.files.extend(exported.files);
    written.errors.splice(0..0, exported.errors);
    for lines in &lines {
        if let Some(error) = lines.problem()
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            let error = Error::new(error).context("cannot write the ndjson report");
            written.errors.push(error);
        }
    }
    if let Some(screen) = &screen {
        screen.written(&written.files);
    }
    warn(&setup.masks, screen.as_deref());
    if !written.errors.is_empty() {
        let errors: Vec<_> = written.errors.iter().map(problem::explain).collect();
        bail!("{}", errors.join("\nError: "));
    }

    if let Some(reason) = broken {
        bail!(reason);
    }

    let passed = runs.iter().all(RunRecord::passed);
    Ok(match stopped_by {
        Some(interrupt) => interrupt.code(),
        None if passed || args.suppress_exit_code => 0,
        None => FAILED,
    })
}

/// Every prompt of the collections to run and of the requests sent along, each name once.
fn questions(jobs: &[Job], rows: &Rows, setup: &Setup) -> Result<Vec<Question>> {
    let mut all: Vec<Question> = vec![];
    for Job { course, .. } in jobs {
        let options = RunOptions {
            environment: setup.environment.clone(),
            globals: setup.globals.clone(),
            selection: course.selection.clone(),
            data: rows.clone(),
            ..RunOptions::default()
        };
        let outside = Outside {
            files: &setup.files,
            is_logged_in: &|_| false,
            find: &|key| course.space.as_ref()?.request_at_home(key, split_key),
            has_answer: &|_, _| false,
        };
        for question in ahead(&course.collection, &options, &outside)?.questions {
            if all.iter().all(|known| known.name != question.name) {
                all.push(question);
            }
        }
    }
    Ok(all)
}

/// Reports the places where secrets could not be masked.
fn warn(masks: &Masks, screen: Option<&Terminal>) {
    let texts = masks.take_warnings();
    if let Some(screen) = screen {
        texts.iter().for_each(|text| screen.warning(text));
    }
}

fn selection(args: &RunArgs) -> Selection {
    if !args.item.is_empty() {
        Selection::InOrder(args.item.clone())
    } else if !args.folder.is_empty() {
        Selection::Only(args.folder.clone())
    } else {
        Selection::All
    }
}

/// When a report goes to stdout the progress moves to stderr, so programs reading the report are not confused.
/// Without a cli report too, since then only the written file names are printed.
fn screen(args: &RunArgs, reports: &Files, setup: &Setup, offset: UtcOffset) -> Terminal {
    let shows_run = shows_run(args);
    let (out, is_terminal): (Box<dyn Write + Send>, bool) = if reports.uses_stdout() || !shows_run {
        (Box::new(io::stderr()), io::stderr().is_terminal())
    } else {
        (Box::new(io::stdout()), io::stdout().is_terminal())
    };
    let style = Style::choose(&args.display, is_terminal);
    let mut screen = Terminal::new(out, style, args.verbose, setup.masks.clone());
    let flags = &args.newman_reports;
    screen.trim = Trim {
        no_banner: flags.reporter_cli_no_banner,
        no_console: flags.reporter_cli_no_console,
        no_tests: flags.reporter_cli_no_assertions,
        no_passed_tests: flags.reporter_cli_no_success_assertions,
        no_summary: flags.reporter_cli_no_summary,
        no_failures: flags.reporter_cli_no_failures,
        clock: flags.reporter_cli_show_timestamps.then_some(offset),
    };
    screen
}

fn shows_run(args: &RunArgs) -> bool {
    args.reporters.contains(&ReporterKind::Cli) && !args.newman_reports.reporter_cli_silent
}
