//! Mọi test đi qua cửa của `App` nằm chung một file chạy. Tách mỗi file một chương trình thì chương trình
//! nào cũng gói lại cả app, khoảng 100 MB, nên vài chục cái là đầy ổ đĩa và chờ link rất lâu.

mod aws;
mod bindings;
mod command_line;
mod compare;
mod cookies;
mod curl;
mod diary;
mod env_file;
mod examples;
mod facts;
mod history;
mod import;
mod import_spec;
mod items;
mod known_workspaces;
mod links;
mod report;
mod responses;
mod search;
mod send;
mod settings;
mod snippet;
mod snippet_leaks;
mod snippet_runs;
mod suggest;
mod support;
mod template;
mod terminal;
mod text;
mod tokens;
mod transfer;
mod trash;
mod variables;
mod workspace;
mod workspace_settings;
