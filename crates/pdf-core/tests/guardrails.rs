use pdf_core::{Document, Filter, Tile, security::*};

fn document(image: &str, extras: &str) -> Document {
    let objects=[
        format!("<< /Type /Catalog /Pages 2 0 R {extras} >>"),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 60] /Resources << /XObject << /Fig 5 0 R >> >> /Contents 6 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 60] /Resources << >> /Contents 6 0 R >>".into(),
        format!("<< {image} /Length 1 >>\nstream\nx\nendstream"),
        "<< /Length 3 >>\nstream\nq Q\nendstream".into(),
    ];
    let mut data = String::from("%PDF-1.7\n");
    let mut xref = String::from("xref\n0 7\n0000000000 65535 f \n");
    for (i, obj) in objects.iter().enumerate() {
        xref.push_str(&format!("{:010} 00000 n \n", data.len()));
        data.push_str(&format!("{} 0 obj\n{obj}\nendobj\n", i + 1));
    }
    let offset = data.len();
    data.push_str(&format!(
        "{xref}trailer\n<< /Root 1 0 R /Size 7 >>\nstartxref\n{offset}\n%%EOF\n"
    ));
    Document::parse(data.into_bytes(), "").unwrap()
}

fn tile(page: usize) -> Tile {
    Tile {
        page,
        turns: 0,
        filter: Filter::Original,
        full: [100, 60],
        origin: [0, 0],
        size: [4, 4],
    }
}

#[test]
fn source_dimensions_are_independent_of_tiny_output() {
    assert_eq!(image_pixels(4096, 4096), Some(MAX_IMAGE_PIXELS));
    for (w, h) in [(0, 1), (8193, 1), (4096, 4097), (u32::MAX, u32::MAX)] {
        assert!(image_pixels(w, h).is_none());
    }
    let doc = document("/Subtype /Image /Width 4097 /Height 4096", "");
    assert!(!doc.permitted(0));
    assert!(doc.page_text(0).truncated);
    assert!(doc.search("anything", || false).incomplete);
    assert!(doc.render(tile(0)).is_none());
    let mut output = [123; 64];
    assert!(doc.render_into(tile(0), &mut output).is_none());
    assert_eq!(output, [123; 64]);
    assert!(doc.render(tile(1)).is_some());
}
#[test]
fn recursion_is_bounded_and_unused_document_actions_are_inert() {
    let recursive = document(
        "/Subtype /Form /Resources << /XObject << /Nested 5 0 R >> >>",
        "",
    );
    assert!(!recursive.permitted(0));
    assert!(recursive.permitted(1));
    let plain = document("/Subtype /Image /Width 1 /Height 1", "");
    let inert = document(
        "/Subtype /Image /Width 1 /Height 1",
        "/OpenAction << /S /JavaScript /JS (ignored) >>",
    );
    assert_eq!(
        inert.render(tile(1)).unwrap(),
        plain.render(tile(1)).unwrap()
    );
    assert_eq!(inert.page_text(1).text, plain.page_text(1).text);
    assert!(inert.outline().is_empty());
}

#[test]
fn invalid_ranges_and_bitmap_arithmetic_fail_closed() {
    let doc = document("/Subtype /Image /Width 1 /Height 1", "");
    assert!(
        doc.render(Tile {
            origin: [u32::MAX, 0],
            ..tile(0)
        })
        .is_none()
    );
    assert!(
        doc.render(Tile {
            full: [u32::MAX, u32::MAX],
            size: [u32::MAX, u32::MAX],
            ..tile(0)
        })
        .is_none()
    );
    let last = pdf_core::Position {
        page: usize::MAX,
        byte: 0,
    };
    assert!(doc.selection(last, last).is_none());
    assert!(doc.search(&"x".repeat(1025), || false).incomplete);
}
