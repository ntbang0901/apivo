use std::io::{Cursor, Write};

use zip::{DateTime, ZipWriter, write::SimpleFileOptions};

use super::OutFile;

/// Pack files into a ZIP. The same content gives the same bytes, so the dates inside the archive
/// are fixed.
pub fn archive(files: &[OutFile]) -> Result<Vec<u8>, String> {
    let failed = |error: &dyn std::fmt::Display| format!("could not compress: {error}");
    let options = SimpleFileOptions::default().last_modified_time(DateTime::default());
    let mut writer = ZipWriter::new(Cursor::new(vec![]));
    for file in files {
        writer
            .start_file(file.path.as_str(), options)
            .map_err(|error| failed(&error))?;
        writer
            .write_all(&file.bytes)
            .map_err(|error| failed(&error))?;
    }
    let done = writer.finish().map_err(|error| failed(&error))?;
    Ok(done.into_inner())
}
