//! Chữ gõ sau một cờ: `@file` đọc từ file, `-` đọc từ stdin, `@@chữ` là chữ bắt đầu bằng "@".

use std::{
    io::{self, IsTerminal},
    path::Path,
};

use anyhow::Result;

use s1post_shared::workspace::real;

use super::find::relative_of;
use crate::{fail::Fail, load};

/// stdin chỉ đọc được một lần, nên chỉ một tùy chọn được dùng `-`.
pub struct Input<'a> {
    used: bool,
    /// Thư mục workspace, nơi các file đính kèm được tính từ đó.
    root: &'a Path,
}

impl<'a> Input<'a> {
    pub fn new(root: &'a Path) -> Self {
        Self { used: false, root }
    }

    /// Đường dẫn file đính kèm để ghi vào request. Người dùng gõ nó từ chỗ đang đứng, còn lúc gửi nó
    /// được tính từ thư mục workspace.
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
