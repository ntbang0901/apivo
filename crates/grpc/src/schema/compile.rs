//! Biên dịch file .proto.

use std::collections::HashMap;

use protox::file::{File, FileResolver, GoogleFileResolver};

use super::{Problem, Schema, gather::Found, mistake::told};

/// Nơi nơi gọi đưa nội dung file vào. Đường dẫn dùng `/`, là đường đã ghép từ thư mục import và tên file.
pub trait Sources {
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

impl Schema {
    /// Những file `files` cần tới, kể cả chính chúng: `(tên import, đường dẫn)`, xếp theo tên. File
    /// thiếu thì không có trong này, phần còn lại vẫn đủ.
    #[must_use]
    pub fn files_used(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> Vec<(String, String)> {
        let (found, _) = Found::gather(sources, files, import_paths);
        let mut used: Vec<_> = found.paths.into_iter().collect();
        used.sort();
        used
    }

    /// `files` và `import_paths` là đường dẫn như `sources` hiểu; `""` là gốc. Import được tìm trong
    /// `import_paths`, rồi thư mục của file import nó, rồi từng thư mục cha.
    pub fn compile(
        sources: &dyn Sources,
        files: &[String],
        import_paths: &[String],
    ) -> Result<Self, Vec<Problem>> {
        let (found, problems) = Found::gather(sources, files, import_paths);
        if !problems.is_empty() {
            return Err(problems);
        }
        let names = found.roots;
        let mut compiler = protox::Compiler::with_file_resolver(Gathered(found.texts));
        compiler.include_source_info(true).include_imports(true);
        for name in &names {
            compiler
                .open_file(name)
                .map_err(|error| vec![problem(&error)])?;
        }
        Ok(Self {
            pool: compiler.descriptor_pool(),
            unusable: vec![],
        })
    }
}

/// Lỗi của trình biên dịch viết `tên:dòng:cột: nội dung`.
pub(super) fn problem(error: &protox::Error) -> Problem {
    // Chỉ bản `Debug` mang chỗ sai.
    let text = format!("{error:?}");
    let mut parts = text.splitn(4, ':');
    let (file, line, column, rest) = (parts.next(), parts.next(), parts.next(), parts.next());
    let number = |part: Option<&str>| part.and_then(|part| part.trim().parse().ok());
    match (number(line), number(column), rest) {
        (Some(line), Some(column), Some(rest)) => Problem {
            file: file.unwrap_or_default().to_owned(),
            line: Some(line),
            column: Some(column),
            text: told(rest.trim()),
            missing: None,
        },
        _ => Problem::about(error.file().unwrap_or_default(), told(&error.to_string())),
    }
}

struct Gathered(HashMap<String, String>);

impl FileResolver for Gathered {
    fn open_file(&self, name: &str) -> Result<File, protox::Error> {
        match self.0.get(name) {
            Some(text) => File::from_source(name, text),
            None => GoogleFileResolver::new().open_file(name),
        }
    }
}
