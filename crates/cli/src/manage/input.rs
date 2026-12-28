//! Text typed after a flag: `@file` reads a file, `-` reads stdin, `@@text` is text starting with "@".

use std::{
    io::{self, IsTerminal},
    path::Path,
};

use anyhow::Result;

use s1post_shared::workspace::real;

use super::find::relative_of;
use crate::{fail::Fail, load};

/// stdin can be read only once, so only one option may use `-`.
pub struct Input<'a> {
    used: bool,
    /// The workspace folder, which attached files are relative to.
    root: &'a Path,
}

impl<'a> Input<'a> {
    pub fn new(root: &'a Path) -> Self {
        Self { used: false, root }
    }

    /// Path of an attached file to write into the request. The user types it from where they are, while at send
    /// time it is resolved from the workspace folder.
    pub fn attachment(&self, typed: &str) -> Result<String> {
        let path = Path::new(typed);
        if path.is_absolute() || typed.contains("{{") || !path.exists() {
            return Ok(typed.to_owned());
        }
        let full = real(path);
        Ok(match full.strip_prefix(real(self.root)) {
            Ok(inside) => relative_of(inside),
            Err(_) => full.display().to_string(),
        })
    }

    pub fn read(&mut self, typed: &str) -> Result<String> {
        if typed == "-" {
            if self.used {
                return Err(Fail::usage("only one option can read from stdin").into());
            }
            self.used = true;
            if io::stdin().is_terminal() {
                return Err(Fail::usage("\"-\" reads stdin: pipe into it or use @file").into());
            }
            return Ok(io::read_to_string(io::stdin())?);
        }
        match typed.strip_prefix('@') {
            Some(rest) if rest.starts_with('@') => Ok(rest.to_owned()),
            Some(path) => load::text(Path::new(path)),
            None => Ok(typed.to_owned()),
        }
    }
}
