//! Những chỗ mà file `.http` trông đúng nhưng gửi đi sai.

use base64::{Engine, engine::general_purpose::STANDARD};

use super::*;

#[test]
fn a_file_kept_inside_the_request_is_written_as_text_or_named() {
    let part = |name: &str, bytes: &[u8]| PartDoc {
        name: name.into(),
        kind: PartKind::File,
        file_name: format!("{name}.bin"),
        content: STANDARD.encode(bytes),
        ..PartDoc::default()
    };
    let doc = RequestDoc {
        name: "Tải".into(),
        method: "POST".into(),
        url: "http://a.vn".into(),
        body: BodyDoc {
            kind: BodyKind::Multipart,
            parts: vec![part("chu", "Số đỏ".as_bytes()), part("anh", &[0xff, 0xd8])],
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let export = Export {
        collections: vec![collection(
            "c",
            CollectionDoc {
                name: "C".into(),
                ..CollectionDoc::default()
            },
            vec![request("r", doc)],
        )],
        ..Export::default()
    };
    let output = write(&Http, &export, json!({}));
    let written = text(&output, "C.http");
    assert!(
        written.contains("filename=\"chu.bin\"\n\nSố đỏ\n"),
        "{written}"
    );
    assert!(written.contains("\n\n< ./anh.bin\n"), "{written}");
    let notes: Vec<String> = output.omissions.iter().map(|one| one.note.text()).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("anh.bin"), "{notes:?}");
}
