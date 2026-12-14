//! Extract in the same cropped, top-left coordinate space as the renderer.
use crate::Document;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, SoftMask, TransformExt,
    font::{Glyph, GlyphRun},
    hayro_cmap::BfString,
    interpret_page,
    kurbo::{BezPath, Rect},
};
use rstar::{
    RTree,
    primitives::{GeomWithData, Rectangle},
};
use std::{
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub page: usize,
    pub byte: usize,
}
#[derive(Debug, Clone)]
pub struct Hit {
    pub page: usize,
    pub bytes: Range<usize>,
}

type Region = GeomWithData<Rectangle<[f32; 2]>, usize>;
#[derive(Default)]
pub struct PageText {
    pub text: String,
    glyphs: Vec<(Range<usize>, [f32; 4])>,
    index: RTree<Region>,
    pub truncated: bool,
}

impl PageText {
    pub fn caret(&self, point: [f32; 2], snap: bool) -> Option<usize> {
        let entry = self.index.nearest_neighbor(&point)?;
        let (span, [x, y, r, b]) = &self.glyphs[entry.data];
        let [px, py] = point;
        if !snap && (px < x - 2. || px > r + 2. || py < y - 2. || py > b + 2.) {
            return None;
        }
        Some(if px < (x + r) * 0.5 {
            span.start
        } else {
            span.end
        })
    }

    pub fn boxes(&self, range: Range<usize>) -> impl Iterator<Item = [f32; 4]> + '_ {
        let first = self.glyphs.partition_point(|(g, _)| g.end <= range.start);
        self.glyphs[first..]
            .iter()
            .take_while(move |(g, _)| g.start < range.end)
            .map(|g| g.1)
    }

    pub fn slice(&self, page: usize, first: Position, last: Position) -> &str {
        let start = if page == first.page { first.byte } else { 0 };
        let end = if page == last.page {
            last.byte
        } else {
            self.text.len()
        };
        self.text.get(start..end).unwrap_or("")
    }
}

// Track original UTF-8 byte offsets through case conversion and whitespace folding.
fn fold(text: &str) -> (String, Vec<usize>) {
    let mut normalized = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for (byte, c) in text.char_indices() {
        if c.is_whitespace() && normalized.ends_with(' ') {
            continue;
        }
        let c = if c.is_whitespace() { ' ' } else { c };
        for lower in c.to_lowercase() {
            normalized.push(lower);
            offsets.resize(normalized.len(), byte);
        }
    }
    offsets.push(text.len());
    (normalized, offsets)
}

#[derive(Default)]
pub struct SearchResults {
    pub hits: Vec<Hit>,
    pub has_text: bool,
    pub incomplete: bool,
}

impl Document {
    pub fn page_text(&self, page: usize) -> PageText {
        self.extract(page, true)
    }
    fn extract(&self, page: usize, spatial: bool) -> PageText {
        let Some(Some([w, h])) = self.sizes.get(page).copied() else {
            return PageText {
                truncated: true,
                ..Default::default()
            };
        };
        let mut sink = Collector {
            spatial,
            ..Default::default()
        };
        let result = catch_unwind(AssertUnwindSafe(|| {
            let page = &self.pdf.pages()[page];
            let mut state = Context::new(
                page.initial_transform(true).to_kurbo(),
                Rect::new(0., 0., w.into(), h.into()),
                &InterpreterCache::new(),
                page.xref(),
                Default::default(),
            );
            interpret_page(page, &mut state, &mut sink);
        }));
        let mut output = sink.page;
        output.truncated |= result.is_err();
        if spatial {
            output.index = RTree::bulk_load(
                output
                    .glyphs
                    .iter()
                    .enumerate()
                    .map(|(i, (_, [x, y, r, b]))| {
                        GeomWithData::new(Rectangle::from_corners([*x, *y], [*r, *b]), i)
                    })
                    .collect(),
            );
        }
        output
    }

    pub fn search(&self, query: &str, cancelled: impl Fn() -> bool) -> SearchResults {
        let mut results = SearchResults::default();
        let (needle, _) = fold(query.trim());
        if needle.is_empty() {
            return results;
        }
        for page in 0..self.sizes.len() {
            if cancelled() {
                break;
            }
            let content = self.extract(page, false);
            results.has_text |= !content.text.trim().is_empty();
            results.incomplete |= content.truncated;
            let (text, offsets) = fold(&content.text);
            for (i, _) in text.match_indices(&needle) {
                if results.hits.len() == 25_000 {
                    results.incomplete = true;
                    return results;
                }
                let end = offsets[i + needle.len() - 1];
                results.hits.push(Hit {
                    page,
                    bytes: offsets[i]..end + content.text[end..].chars().next().unwrap().len_utf8(),
                });
            }
        }
        results
    }

    pub fn selection(&self, first: Position, last: Position) -> Option<String> {
        let mut out = String::new();
        for page in first.page..=last.page {
            let text = self.extract(page, false);
            let part = text.slice(page, first, last);
            if part.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            if out.len() + part.len() > 4 * 1024 * 1024 {
                return None;
            }
            out.push_str(part);
        }
        Some(out)
    }

    pub fn has_external_graphics(&self, page: usize) -> bool {
        self.pdf
            .pages()
            .get(page)
            .is_some_and(|p| !p.resources().x_objects.is_empty())
    }
}

#[derive(Default)]
struct Collector {
    page: PageText,
    spatial: bool,
    previous: Option<[f32; 4]>,
    last_fill: Option<(u32, [f64; 6], usize)>,
}

impl<'a> Device<'a> for Collector {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        let Some(first) = run.glyphs().first() else {
            return;
        };
        let key = (
            first.char_code(),
            (props.transform * first.transform()).as_coeffs(),
            run.glyphs().len(),
        );
        if matches!(mode, DrawMode::Stroke(_)) && self.last_fill.take() == Some(key) {
            return;
        }
        self.last_fill = matches!(mode, DrawMode::Fill(_)).then_some(key);
        for glyph in run.glyphs() {
            if self.page.text.len() >= 65536 {
                self.page.truncated = true;
                break;
            }
            let Some(value) = glyph.as_unicode() else {
                continue;
            };
            let width = match &**glyph {
                Glyph::Outline(g) => g.advance_width().unwrap_or(500.),
                Glyph::Type3(_) => 500.,
            }
            .clamp(60., 3000.);
            let t = props.transform * glyph.transform();
            let rect = t.transform_rect_bbox(Rect::new(0., -210., width.into(), 810.));
            let bounds = [
                rect.x0 as f32,
                rect.y0 as f32,
                rect.x1 as f32,
                rect.y1 as f32,
            ];
            if !bounds.iter().all(|n| n.is_finite()) || rect.is_zero_area() {
                continue;
            }
            let [x, y, _, b] = bounds;
            let text = &mut self.page.text;
            if let Some([_, top, right, bottom]) = self.previous {
                let height = (bottom - top).min(b - y);
                if b.min(bottom) - y.max(top) < height * 0.35 {
                    text.push('\n');
                } else if x - right > height * 0.17 && !text.ends_with(char::is_whitespace) {
                    text.push(' ');
                }
            }
            let start = text.len();
            match value {
                BfString::Char(c) => text.push(c),
                BfString::String(s) => text.push_str(&s),
            }
            if self.spatial && text.len() > start {
                self.page.glyphs.push((start..text.len(), bounds));
            }
            self.previous = Some(bounds);
        }
    }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_clip_rect(&mut self, _: &Rect) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
