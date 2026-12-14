use pdf_core::{Document, Position};

fn sample() -> Document {
    Document::parse(include_bytes!("fixtures/navigation.pdf").to_vec(), "").unwrap()
}
#[test]
fn resolves_nested_bookmarks() {
    let items = sample().outline();
    assert_eq!(items.len(), 3);
    assert_eq!(items[1].title, "Section two");
    assert_eq!(items[1].depth, 1);
    assert_eq!(
        items.iter().map(|b| b.page).collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2)]
    );
}
#[test]
fn extracts_searches_and_copies_original_bytes() {
    let doc = sample();
    let page = doc.page_text(0);
    assert_eq!(page.text, "Alpha Beta 1\nSecond line");
    let results = doc.search("alpha   BETA", || false);
    assert_eq!(results.hits.len(), 3);
    assert_eq!(results.hits[2].page, 2);
    let hit = &results.hits[0];
    assert_eq!(&page.text[hit.bytes.clone()], "Alpha Beta");
    assert_eq!(page.boxes(hit.bytes.clone()).count(), 10);
    assert_eq!(page.caret([51., 75.], false), Some(0));
    assert_eq!(page.caret([520., 75.], false), None);
    assert_eq!(
        doc.selection(
            Position { page: 0, byte: 13 },
            Position { page: 1, byte: 5 }
        )
        .unwrap(),
        "Second line\nAlpha"
    );
    assert_eq!(doc.search("1 second", || false).hits.len(), 1);
    assert!(doc.search("line", || true).hits.is_empty());
}
