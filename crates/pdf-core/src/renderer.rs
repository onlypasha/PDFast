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
    fn raster(&self, tile: Tile, rgba: &mut [u8], direct: bool) -> Option<bool> {
        if !tile.valid()
            || rgba.len() != (tile.size[0] * tile.size[1] * 4) as usize
            || !self.permitted(tile.page)
        {
            return None;
        }
        let target = PixmapMut::new(tile.size[0] as u16, tile.size[1] as u16, rgba)?;
        let [w, h] = (*self.sizes.get(tile.page)?)?;
        let page = self.pdf.pages().get(tile.page)?;
        let (w, h) = (w as f64, h as f64);
        let (rotation, width, height) = match tile.turns {
            1 => (Affine::new([0., 1., -1., 0., h, 0.]), h, w),
            2 => (Affine::new([-1., 0., 0., -1., w, h]), w, h),
            3 => (Affine::new([0., -1., 1., 0., 0., w]), h, w),
            _ => (Affine::IDENTITY, w, h),
        };
        // Clip in device space. No full-page allocation even for a tiny edge tile.
        let transform = Affine::translate((-(tile.origin[0] as f64), -(tile.origin[1] as f64)))
            * Affine::scale_non_uniform(tile.full[0] as f64 / width, tile.full[1] as f64 / height)
            * rotation
            * page.initial_transform(true).to_kurbo();
        let mut ctx = RenderContext::new(tile.size[0] as u16, tile.size[1] as u16);
        let fast = direct && crate::jpeg::paint(page, transform, &mut ctx);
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
