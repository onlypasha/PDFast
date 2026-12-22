use crate::{Document, security::*};
use hayro::{
    RenderCache,
    hayro_interpret::util::TransformExt,
    kurbo::Affine,
    vello_cpu::{
        PixmapMut, RasterizerSettings, RenderContext, TargetInit, color::palette::css::WHITE,
    },
};

pub const TILE: u32 = 512;

#[derive(
    Default, Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Filter {
    #[default]
    Original,
    Dark,
    Sepia,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Tile {
    pub page: usize,
    pub turns: u8,
    pub filter: Filter,
    /// Entire rotated page in physical pixels.
    pub full: [u32; 2],
    pub origin: [u32; 2],
    pub size: [u32; 2],
}

impl Tile {
    pub fn valid(self) -> bool {
        fits_bitmap(self.size)
            && self.turns < 4
            && (0..2).all(|i| {
                self.full[i] <= 4_000_000
                    && self.origin[i]
                        .checked_add(self.size[i])
                        .is_some_and(|v| v <= self.full[i])
            })
    }
}

impl Document {
    pub fn render(&self, tile: Tile) -> Option<Vec<u8>> {
        if !tile.valid() || !self.permitted(tile.page) {
            return None;
        }
        let mut rgba = vec![0; (tile.size[0] * tile.size[1] * 4) as usize];
        self.render_into(tile, &mut rgba)?;
        Some(rgba)
    }

    /// Fill an exact-size caller-owned RGBA buffer without a second pixmap.
    pub fn render_into(&self, tile: Tile, rgba: &mut [u8]) -> Option<()> {
        self.raster(tile, rgba, true).map(|_| ())
    }

    /// Render a full page as sequential horizontal bands using a single
    /// reusable buffer. `emit(y, band_rgba)` returns `true` to continue or
    /// `false` to stop cleanly between bands.
    pub fn render_print_bands(
        &self,
        page: usize,
        turns: u8,
        full: [u32; 2],
        band_rows: u32,
        mut emit: impl FnMut(u32, &[u8]) -> bool,
    ) -> Option<()> {
        if !(1..=MAX_BITMAP_SIDE).contains(&full[0])
            || !(1..=MAX_BITMAP_SIDE).contains(&full[1])
            || band_rows == 0
            || !fits_bitmap([full[0], band_rows.min(full[1])])
            || turns >= 4
            || !self.permitted(page)
        {
            return None;
        }
        let [w, h] = (*self.sizes.get(page)?)?;
        let pdf_page = self.pdf.pages().get(page)?;
        let stride = full[0] as usize * 4;
        let max_rows = band_rows.min(full[1]);
        let mut rgba = vec![0u8; stride * max_rows as usize];

        if crate::ccitt::streamable_page_image(pdf_page).is_some() {
            for y in (0..full[1]).step_by(band_rows as usize) {
                let rows = band_rows.min(full[1] - y);
                let len = stride * rows as usize;
                let transform = self.page_transform(pdf_page, [w, h], turns, full, [0, y]);
                if crate::ccitt::paint_into(pdf_page, transform, [full[0], rows], &mut rgba[..len])
                    != Some(true)
                {
                    return None;
                }
                if !emit(y, &rgba[..len]) {
                    break;
                }
            }
            return Some(());
        }

        let transform = self.page_transform(pdf_page, [w, h], turns, full, [0, 0]);
        let mut ctx = RenderContext::new(full[0] as u16, full[1] as u16);
        let fast = crate::jpeg::paint(pdf_page, transform, &mut ctx);
        if !fast {
            hayro::render_into(
                pdf_page,
                &RenderCache::new(),
                &Default::default(),
                &Default::default(),
                &mut ctx,
                transform,
            );
        }
        ctx.flush();
        let mut resources = Default::default();
        for y in (0..full[1]).step_by(band_rows as usize) {
            let rows = band_rows.min(full[1] - y);
            let len = stride * rows as usize;
            let target = PixmapMut::new(full[0] as u16, rows as u16, &mut rgba[..len])?;
            ctx.render_with(
                target,
                &mut resources,
                RasterizerSettings {
                    target_init: TargetInit::Clear(WHITE),
                    offset: (0, -(y as i32)),
                    ..Default::default()
                },
            );
            if !emit(y, &rgba[..len]) {
                break;
            }
        }
        Some(())
    }

    fn page_transform(
        &self,
        page: &hayro::hayro_syntax::page::Page<'_>,
        dims: [f32; 2],
        turns: u8,
        full: [u32; 2],
        origin: [u32; 2],
    ) -> Affine {
        let (w, h) = (dims[0] as f64, dims[1] as f64);
        let (rotation, width, height) = match turns {
            1 => (Affine::new([0., 1., -1., 0., h, 0.]), h, w),
            2 => (Affine::new([-1., 0., 0., -1., w, h]), w, h),
            3 => (Affine::new([0., -1., 1., 0., 0., w]), h, w),
            _ => (Affine::IDENTITY, w, h),
        };
        Affine::translate((-(origin[0] as f64), -(origin[1] as f64)))
            * Affine::scale_non_uniform(full[0] as f64 / width, full[1] as f64 / height)
            * rotation
            * page.initial_transform(true).to_kurbo()
    }

    fn raster(&self, tile: Tile, rgba: &mut [u8], direct: bool) -> Option<bool> {
        if !tile.valid()
            || rgba.len() != (tile.size[0] * tile.size[1] * 4) as usize
            || !self.permitted(tile.page)
        {
            return None;
        }
        let dims = (*self.sizes.get(tile.page)?)?;
        let page = self.pdf.pages().get(tile.page)?;
        // Clip in device space. No full-page allocation even for a tiny edge tile.
        let transform = self.page_transform(page, dims, tile.turns, tile.full, tile.origin);
        let fast = if direct {
            match crate::ccitt::paint_into(page, transform, tile.size, rgba) {
                Some(true) => true,
                None => return None,
                Some(false) => {
                    let target = PixmapMut::new(tile.size[0] as u16, tile.size[1] as u16, rgba)?;
                    let mut ctx = RenderContext::new(tile.size[0] as u16, tile.size[1] as u16);
                    let fast = crate::jpeg::paint(page, transform, &mut ctx);
                    if !fast {
                        hayro::render_into(
                            page,
                            &RenderCache::new(),
                            &Default::default(),
                            &Default::default(),
                            &mut ctx,
                            transform,
                        );
                    }
                    ctx.flush();
                    ctx.render_with(
                        target,
                        &mut Default::default(),
                        RasterizerSettings {
                            target_init: TargetInit::Clear(WHITE),
                            ..Default::default()
                        },
                    );
                    fast
                }
            }
        } else {
            let target = PixmapMut::new(tile.size[0] as u16, tile.size[1] as u16, rgba)?;
            let mut ctx = RenderContext::new(tile.size[0] as u16, tile.size[1] as u16);
            hayro::render_into(
                page,
                &RenderCache::new(),
                &Default::default(),
                &Default::default(),
                &mut ctx,
                transform,
            );
            ctx.flush();
            ctx.render_with(
                target,
                &mut Default::default(),
                RasterizerSettings {
                    target_init: TargetInit::Clear(WHITE),
                    ..Default::default()
                },
            );
            false
        };
        if tile.filter != Filter::Original {
            for pixel in rgba.as_chunks_mut::<4>().0 {
                let y = (54 * pixel[0] as u32 + 183 * pixel[1] as u32 + 19 * pixel[2] as u32) >> 8;
                let channels = match tile.filter {
                    Filter::Dark => [
                        233 - 204 * y / 255,
                        235 - 204 * y / 255,
                        240 - 204 * y / 255,
                    ],
                    _ => [52 + 197 * y / 255, 40 + 198 * y / 255, 27 + 184 * y / 255],
                };
                pixel[..3].copy_from_slice(&channels.map(|v| v as u8));
            }
        }
        Some(fast)
    }
}

#[test]
#[ignore = "Run tools/daily_use.py --fixtures-only first"]
fn direct_jpeg_matches_hayro() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/daily/scan.pdf");
    let doc = Document::open(&path, "").unwrap();
    for page in 0..12 {
        let turns = (page % 4) as u8;
        let full = if turns.is_multiple_of(2) {
            [1715, 2229]
        } else {
            [2229, 1715]
        };
        let tile = Tile {
            page,
            turns,
            filter: Filter::Original,
            full,
            origin: [73, 201],
            size: [512; 2],
        };
        let mut actual = vec![0; 512 * 512 * 4];
        let mut reference = actual.clone();
        assert_eq!(doc.raster(tile, &mut actual, true), Some(true));
        assert_eq!(doc.raster(tile, &mut reference, false), Some(false));
        assert!(
            actual == reference,
            "page {page}: {} different bytes",
            actual
                .iter()
                .zip(reference)
                .filter(|(a, b)| **a != *b)
                .count()
        );
    }
    let tile = Tile {
        page: 0,
        turns: 0,
        filter: Filter::Original,
        full: [631, 820],
        origin: [0, 0],
        size: [512; 2],
    };
    assert_eq!(
        doc.raster(tile, &mut vec![0; 512 * 512 * 4], true),
        Some(false)
    );
}
