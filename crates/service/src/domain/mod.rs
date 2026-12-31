//! Each file is one area and declares its own methods.

pub(crate) mod agent;
pub(crate) mod app;
pub(crate) mod asks;
pub(crate) mod change;
pub(crate) mod chat;
pub(crate) mod check;
pub(crate) mod command_line;
pub(crate) mod compare;
pub(crate) mod console;
pub(crate) mod cookies;
pub(crate) mod curl;
pub(crate) mod dataset;
pub(crate) mod example;
pub(crate) mod export;
pub(crate) mod facts;
pub(crate) mod file;
pub(crate) mod git;
pub(crate) mod grpc;
pub(crate) mod history;
pub(crate) mod import;
pub(crate) mod intro;
pub(crate) mod item;
pub(crate) mod keystore;
pub(crate) mod live;
pub(crate) mod login;
pub(crate) mod mock;
pub(crate) mod monitor;
pub(crate) mod preferences;
pub(crate) mod presets;
pub(crate) mod problem;
pub(crate) mod remote;
pub(crate) mod rename;
pub(crate) mod request;
pub(crate) mod response;
pub(crate) mod run;
pub(crate) mod scan;
pub(crate) mod search;
pub(crate) mod snippet;
pub(crate) mod socket;
pub(crate) mod spec;
pub(crate) mod suggest;
pub(crate) mod sync;
pub(crate) mod template;
pub(crate) mod terminal;
pub(crate) mod text;
pub(crate) mod token;
pub(crate) mod trash;
pub(crate) mod variables;
pub(crate) mod vault;
pub(crate) mod workspace;

use crate::route::Route;

pub(crate) fn routes() -> Vec<Route> {
    [
        agent::routes(),
        app::routes(),
        asks::routes(),
        change::routes(),
        chat::routes(),
        check::routes(),
        command_line::routes(),
        compare::routes(),
        console::routes(),
        cookies::routes(),
        curl::routes(),
        dataset::routes(),
        example::routes(),
        export::routes(),
        facts::routes(),
        file::routes(),
        git::routes(),
        grpc::routes(),
        history::routes(),
        import::routes(),
        intro::routes(),
        item::routes(),
        keystore::routes(),
        live::routes(),
        login::routes(),
        mock::routes(),
        monitor::routes(),
        preferences::routes(),
        presets::routes(),
        problem::routes(),
        remote::routes(),
        rename::routes(),
        request::routes(),
        response::routes(),
        run::routes(),
        scan::routes(),
        search::routes(),
        snippet::routes(),
        socket::routes(),
        spec::routes(),
        suggest::routes(),
        sync::routes(),
        template::routes(),
        terminal::routes(),
        text::routes(),
        token::routes(),
        trash::routes(),
        variables::routes(),
        vault::routes(),
        crate::visualizer::routes(),
        workspace::routes(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
