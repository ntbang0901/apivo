use std::path::Path;

/// Extensions that must map differently from `mime_guess`. Servers filter uploads by these types.
const LIKE_POSTMAN: &[(&str, &str)] = &[
    ("aac", "audio/x-aac"),
    ("aif", "audio/x-aiff"),
    ("aifc", "audio/x-aiff"),
    ("aiff", "audio/x-aiff"),
    ("amr", "audio/amr"),
    ("asc", "application/pgp-keys"),
    ("asm", "text/x-asm"),
    ("c", "text/x-c"),
    ("cab", "application/vnd.ms-cab-compressed"),
    ("cc", "text/x-c"),
    ("cer", "application/pkix-cert"),
    ("cfg", "application/octet-stream"),
    ("cjs", "application/node"),
    ("class", "application/java-vm"),
    ("cpp", "text/x-c"),
    ("cs", "application/octet-stream"),
    ("cxx", "text/x-c"),
    ("deb", "application/x-debian-package"),
    ("dmg", "application/x-apple-diskimage"),
    ("dtd", "application/xml-dtd"),
    ("dwg", "image/vnd.dwg"),
    ("dxf", "image/vnd.dxf"),
    ("emf", "image/emf"),
    ("es", "application/ecmascript"),
    ("exe", "application/x-msdos-program"),
    ("flac", "audio/x-flac"),
    ("h", "text/x-c"),
    ("hpp", "application/octet-stream"),
    ("ico", "image/vnd.microsoft.icon"),
    ("ipa", "application/octet-stream"),
    ("iso", "application/x-iso9660-image"),
    ("java", "text/x-java-source"),
    ("jfif", "application/octet-stream"),
    ("js", "application/javascript"),
    ("jsx", "text/jsx"),
    ("jxl", "application/octet-stream"),
    ("key", "application/vnd.apple.keynote"),
    ("m3u8", "application/vnd.apple.mpegurl"),
    ("m4a", "audio/mp4"),
    ("map", "application/json"),
    ("mdx", "text/mdx"),
    ("mid", "audio/midi"),
    ("midi", "audio/midi"),
    ("msi", "application/x-msdownload"),
    ("obj", "model/obj"),
    ("otf", "font/otf"),
    ("owl", "application/rdf+xml"),
    ("parquet", "application/octet-stream"),
    ("pcx", "image/vnd.zbrush.pcx"),
    ("pfb", "application/x-font-type1"),
    ("psd", "image/vnd.adobe.photoshop"),
    ("py", "application/octet-stream"),
    ("rar", "application/vnd.rar"),
    ("roff", "text/troff"),
    ("rpm", "application/x-redhat-package-manager"),
    ("rs", "application/rls-services+xml"),
    ("s", "text/x-asm"),
    ("step", "application/octet-stream"),
    ("stl", "model/stl"),
    ("stp", "application/octet-stream"),
    ("tgz", "application/octet-stream"),
    ("toml", "application/toml"),
    ("ts", "video/mp2t"),
    ("usdz", "model/vnd.usdz+zip"),
    ("vb", "application/octet-stream"),
    ("vcs", "text/x-vcalendar"),
    ("wav", "audio/wave"),
    ("wmf", "image/wmf"),
    ("woff", "font/woff"),
    ("wrl", "model/vrml"),
    ("wsdl", "application/wsdl+xml"),
    ("xlam", "application/vnd.ms-excel.addin.macroenabled.12"),
    ("xlf", "application/xliff+xml"),
    (
        "xlsb",
        "application/vnd.ms-excel.sheet.binary.macroenabled.12",
    ),
    ("xlsm", "application/vnd.ms-excel.sheet.macroenabled.12"),
    ("xml", "application/xml"),
    ("xsd", "application/xml"),
    ("xsl", "application/xml"),
    ("xslt", "application/xslt+xml"),
    ("yaml", "text/yaml"),
    ("yml", "text/yaml"),
    ("z", "application/octet-stream"),
];

/// The content type guessed from the file extension.
pub fn content_type(path: &Path) -> String {
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let own = LIKE_POSTMAN.iter().find(|(known, _)| *known == extension);
    match own {
        Some((_, kind)) => (*kind).to_owned(),
        None => mime_guess::from_path(path)
            .first_or_octet_stream()
            .essence_str()
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_by_extension() {
        for (name, expected) in [
            ("a.json", "application/json"),
            ("a.txt", "text/plain"),
            ("ảnh đẹp.PNG", "image/png"),
            ("A.XML", "application/xml"),
            ("noext", "application/octet-stream"),
        ] {
            assert_eq!(content_type(Path::new(name)), expected, "{name}");
        }
    }
}
