use pdf_core::{Document, Filter, OpenError, Tile};

#[test]
fn opens_password_protected_documents() {
    for mode in ["RC4-128", "AES-128", "AES-256"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/{mode}.pdf"));
        for password in ["", "wrong"] {
            assert!(
                matches!(Document::open(&path, password), Err(OpenError::Locked)),
                "{mode}"
            );
        }
        let doc = Document::open(&path, "reader").unwrap();
        assert_eq!(doc.sizes, [Some([600., 780.])]);
        let rgba = doc.render(tile()).unwrap();
        assert!(rgba[0] < 60, "{mode} content should be dark blue");
    }
}

fn sample() -> Document {
    page_with("1 0 0 rg 0 40 30 20 re f")
}

fn page_with(stream: &str) -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 60] /Resources << >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ),
    ];
    let mut data = String::from("%PDF-1.7\n");
    let mut xref = String::from("xref\n0 5\n0000000000 65535 f \n");
    for (i, text) in objects.iter().enumerate() {
        xref.push_str(&format!("{:010} 00000 n \n", data.len()));
        data.push_str(&format!("{} 0 obj\n{text}\nendobj\n", i + 1));
    }
    let offset = data.len();
    data.push_str(&format!(
        "{xref}trailer\n<< /Root 1 0 R /Size 5 >>\nstartxref\n{offset}\n%%EOF\n"
    ));
    Document::parse(data.into_bytes(), "").unwrap()
}
fn tile() -> Tile {
    Tile {
        page: 0,
        turns: 0,
        filter: Filter::Original,
        full: [100, 60],
        origin: [0, 0],
        size: [100, 60],
    }
}

// Structured rendering fuzz test. Generate valid pages with integer geometry
// and compare each random crop against both the whole page and a known pixel.
#[test]
fn generated_page_crops() {
    fn number(key: &str, fallback: u64) -> u64 {
        std::env::var(key).map_or(fallback, |v| v.parse().expect("expected decimal integer"))
    }
    let seed = number("PDFAST_SEED", 20261216);
    let cases = number("PDFAST_CASES", 32);
    assert!((1..=10000).contains(&cases));
    let mut state = seed;
    let mut next = |limit: u32| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 32) as u32 % limit
    };
    for case in 0..cases {
        let x = next(100);
        let y = next(60);
        let w = 1 + next(100 - x);
        let h = 1 + next(60 - y);
        let rgb = [next(2), next(2), next(2)];
        let [r, g, b] = rgb;
        let doc = page_with(&format!("{r} {g} {b} rg {x} {y} {w} {h} re f"));
        let turns = next(4) as u8;
        let full = if turns.is_multiple_of(2) {
            [100, 60]
        } else {
            [60, 100]
        };
        let page = Tile {
            turns,
            full,
            size: full,
            ..tile()
        };
        let image = doc.render(page).unwrap();
        let (px, py) = match turns {
            0 => (x, 59 - y),
            1 => (y, x),
            2 => (99 - x, y),
            _ => (59 - y, 99 - x),
        };
        let i = ((py * full[0] + px) * 4) as usize;
        assert_eq!(
            &image[i..i + 4],
            &[r as u8 * 255, g as u8 * 255, b as u8 * 255, 255],
            "seed={seed} case={case}"
        );
        // Keep the unfiltered known-pixel oracle above. Independently compare
        // cropped and full rendering across all three display filters.
        let filter = [Filter::Original, Filter::Dark, Filter::Sepia][(case % 3) as usize];
        let page = Tile { filter, ..page };
        let image = if filter == Filter::Original {
            image
        } else {
            doc.render(page).unwrap()
        };
        let origin = [next(full[0]), next(full[1])];
        let size = [1 + next(full[0] - origin[0]), 1 + next(full[1] - origin[1])];
        let crop = doc
            .render(Tile {
                origin,
                size,
                ..page
            })
            .unwrap();
        let stride = size[0] as usize * 4;
        for (j, row) in crop.chunks_exact(stride).enumerate() {
            let at = ((origin[1] as usize + j) * full[0] as usize + origin[0] as usize) * 4;
            assert_eq!(
                row,
                &image[at..at + stride],
                "seed={seed} case={case} row={j}"
            );
        }
    }
}
#[test]
fn direct_render_checks_buffer_size_and_preserves_pixel_order() {
    let doc = sample();
    let mut bytes = vec![42; 100 * 60 * 4];
    assert!(doc.render_into(tile(), &mut bytes[1..]).is_none());
    assert!(bytes.iter().all(|b| *b == 42));
    doc.render_into(tile(), &mut bytes).unwrap();
    assert_eq!(&bytes[..4], &[255, 0, 0, 255]);
    assert_eq!(&bytes[bytes.len() - 4..], &[255; 4]);
}

#[test]
fn crop_matches_full_page_pixels() {
    let doc = sample();
    let whole = doc.render(tile()).unwrap();
    let crop = doc
        .render(Tile {
            origin: [20, 10],
            size: [16, 16],
            ..tile()
        })
        .unwrap();
    assert_eq!(&crop[..4], &[255, 0, 0, 255]);
    for y in 0..16 {
        let i = ((y + 10) * 100 + 20) * 4;
        assert_eq!(&whole[i..i + 64], &crop[y * 64..y * 64 + 64]);
    }
}
#[test]
fn rotates_clockwise_in_quarter_turns() {
    let doc = sample();
    for (turns, x, y) in [(0, 10, 10), (1, 50, 10), (2, 90, 50), (3, 10, 90)] {
        let size = if turns % 2 == 0 { [100, 60] } else { [60, 100] };
        let image = doc
            .render(Tile {
                turns,
                full: size,
                size,
                ..tile()
            })
            .unwrap();
        let i = ((y * size[0] + x) * 4) as usize;
        assert_eq!(&image[i..i + 4], &[255, 0, 0, 255]);
    }
}
#[test]
fn filters_are_opaque_and_independent() {
    let doc = sample();
    for (filter, expected) in [
        (Filter::Dark, [29, 31, 36, 255]),
        (Filter::Sepia, [249, 238, 211, 255]),
        (Filter::Original, [255; 4]),
    ] {
        let rgba = doc.render(Tile { filter, ..tile() }).unwrap();
        assert_eq!(&rgba[rgba.len() - 4..], &expected);
    }
}
#[test]
fn rejects_bad_inputs_before_rasterizing() {
    assert!(matches!(
        Document::parse(vec![0; 200], ""),
        Err(OpenError::Failed(_))
    ));
    let doc = sample();
    for t in [
        Tile {
            origin: [u32::MAX, 0],
            ..tile()
        },
        Tile {
            size: [0, 1],
            ..tile()
        },
        Tile { page: 1, ..tile() },
        Tile {
            full: [4096; 2],
            size: [4096; 2],
            ..tile()
        },
    ] {
        assert!(doc.render(t).is_none());
    }
}
