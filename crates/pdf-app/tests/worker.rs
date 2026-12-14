//! Drive exactly the PDF process shipped in the viewer, including the native job.
#[allow(dead_code)]
#[path = "../src/worker/isolated.rs"]
mod isolated;

use pdf_core::{Filter, OpenError, Position, Tile};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pdf-core/tests/fixtures")
        .join(name)
}
fn open(name: &str, password: &str) -> Result<isolated::Document, OpenError> {
    isolated::Document::open_in(
        Path::new(env!("CARGO_BIN_EXE_pdfast")),
        &fixture(name),
        password,
    )
}
#[test]
fn process_returns_same_pixels_text_and_local_bookmarks() {
    let doc = open("navigation.pdf", "").unwrap();
    let reference = pdf_core::Document::open(&fixture("navigation.pdf"), "").unwrap();
    assert_eq!(doc.sizes, reference.sizes);
    let tile = Tile {
        page: 1,
        origin: [12, 16],
        full: [600, 780],
        size: [200, 300],
        turns: 0,
        filter: Filter::Original,
    };
    let mut pixels = vec![0; 200 * 300 * 4];
    doc.render_into(tile, &mut pixels).unwrap();
    assert!(reference.render(tile).unwrap() == pixels);
    let text = doc.page_text(0);
    assert_eq!(text.caret([51., 75.], false), Some(0));
    assert_eq!(doc.search("alpha", || false).hits.len(), 3);
    assert_eq!(
        doc.selection(
            Position { page: 0, byte: 13 },
            Position { page: 1, byte: 5 }
        )
        .unwrap(),
        "Second line\nAlpha"
    );
    assert_eq!(doc.outline()[1].page, Some(1));
    assert!(!doc.failed());
}
#[test]
fn private_password_pipe_and_failed_document_do_not_affect_another_tab() {
    let healthy = open("navigation.pdf", "").unwrap();
    assert!(matches!(open("AES-128.pdf", ""), Err(OpenError::Locked)));
    let protected = open("AES-128.pdf", "reader").unwrap();
    assert_eq!(protected.sizes.len(), 1);
    assert!(open("not-a-file.pdf", "").is_err());
    assert_eq!(healthy.page_text(0).text, "Alpha Beta 1\nSecond line");
    assert!(!healthy.failed());
}
