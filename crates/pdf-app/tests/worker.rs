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

/// tools/sample.py generates valid documents locally: no external PDFs or credentials.
/// Run with python tools/sample.py 1 3 12, then the exact ignored test below.
#[test]
#[ignore = "requires locally generated sample PDFs"]
fn offline_worker_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let exe = Path::new(env!("CARGO_BIN_EXE_pdfast"));
    for n in [1_usize, 3, 12] {
        let path = root.join(format!("bench-{n}.pdf"));
        let doc = isolated::Document::open_in(exe, &path, "").unwrap();
        assert_eq!(doc.sizes, vec![Some([600., 780.]); n]);
        for page in 0..n {
            let text = doc.page_text(page).text;
            assert!(
                text.contains(&format!("Section {}.01", page + 1)),
                "{} page {}: missing text",
                path.display(),
                page + 1
            );
            let size = [100, 130];
            let tile = Tile {
                page,
                full: size,
                origin: [0, 0],
                size,
                turns: 0,
                filter: Filter::Original,
            };
            let mut pixels = vec![0; 100 * 130 * 4];
            doc.render_into(tile, &mut pixels).unwrap();
            // The top-left pixel is inside a blue banner; the last is white.
            assert!(pixels[2] > pixels[0], "document={n} page={page}");
            assert_eq!(&pixels[pixels.len() - 4..], &[255; 4]);
            assert!(!doc.failed(), "document={n} page={page}");
        }
    }
    for mode in ["AES-128", "AES-256", "RC4-128"] {
        let file = format!("{mode}.pdf");
        assert!(matches!(open(&file, ""), Err(OpenError::Locked)));
        let doc = open(&file, "reader").unwrap();
        assert_eq!(doc.sizes, [Some([600., 780.])]);
        assert!(!doc.failed());
    }
}

/// Run with tools/corpus.ps1 after building the release viewer.
#[test]
#[ignore = "requires the pinned public PDF corpus"]
fn public_corpus() {
    use std::io::Write;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let exe = root
        .join("release")
        .join(format!("pdfast{}", std::env::consts::EXE_SUFFIX));
    assert!(exe.exists());
    let mut results = std::fs::File::create(root.join("corpus-results.csv")).unwrap();
    writeln!(results, "file,pages,sampled,first_page_chars,status").unwrap();
    let mut failures = 0;
    for row in include_str!("../../../docs/profiling/corpus-030.csv")
        .lines()
        .skip(1)
    {
        let file = row.split(',').next().unwrap().trim_matches('"');
        // The pinned 1930 form contains 1-bit CCITT images over 21 MP
        // on every page. Require a clean refusal, never a worker exit.
        let oversized = file == "f1040--1930.pdf";
        let (mut count, mut sampled, mut chars) = (0, 0, 0);
        let outcome = (|| {
            let doc = isolated::Document::open_in(&exe, &root.join("real").join(file), "")
                .map_err(|_| "open")?;
            count = doc.sizes.len();
            chars = doc.page_text(0).text.chars().count();
            if doc.failed() {
                return Err("text");
            }
            let mut pages = vec![0, count / 2, count - 1];
            pages.dedup();
            for page in pages {
                let dims = doc.sizes[page].ok_or("dimensions")?;
                let size = dims.map(|v| (800. * v / dims[0].max(dims[1])).round().max(1.) as u32);
                let tile = Tile {
                    page,
                    origin: [0, 0],
                    full: size,
                    size,
                    turns: 0,
                    filter: Filter::Original,
                };
                let result = doc.display(tile);
                if oversized {
                    if result.is_some() || doc.failed() {
                        return Err("unexpected image limit behavior");
                    }
                    let _ = doc.outline();
                    if doc.failed() {
                        return Err("worker stopped after rejection");
                    }
                    continue;
                }
                let (_, pixels) = result.ok_or("render")?;
                if pixels.is_empty() || doc.failed() {
                    return Err("pixels");
                }
                sampled += 1;
            }
            Ok(())
        })();
        failures += usize::from(outcome.is_err());
        writeln!(
            results,
            "{file},{count},{sampled},{chars},{}",
            outcome
                .err()
                .unwrap_or(if oversized { "image_limit" } else { "ok" })
        )
        .unwrap();
    }
    assert_eq!(failures, 0);
}
