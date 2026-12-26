//! Chữ gõ sau một cờ: `@file` đọc từ file, `-` đọc từ stdin, `@@chữ` là chữ bắt đầu bằng "@".

use std::{
    io::{self, IsTerminal},
    path::Path,
};

use anyhow::Result;

use crate::{fail::Fail, load};

/// stdin chỉ đọc được một lần, nên chỉ một tùy chọn được dùng `-`.
#[derive(Default)]
pub struct Input {
    used: bool,
}

impl Input {
    pub fn read(&mut self, typed: &str) -> Result<String> {
        if typed == "-" {
            if self.used {
                return Err(Fail::usage("chỉ một tùy chọn đọc được từ stdin").into());
            }
            self.used = true;
            if io::stdin().is_terminal() {
                return Err(Fail::usage("\"-\" đọc từ stdin, hãy nối ống hoặc dùng @file").into());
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
