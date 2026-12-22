mod gpu;
use eframe::egui::{
    Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, pos2,
};
use lru::LruCache;
use pdf_core::Tile;
use pdf_core::pixels::Encoding;
use std::collections::HashSet;
use std::sync::Arc;

pub type Key = (u64, Tile);
const MIN_BUDGET: usize = 8 * 1024 * 1024;
const MAX_BUDGET: usize = 48 * 1024 * 1024;

pub struct Cache {
    textures: LruCache<Key, Texture>,
    gpu: Option<gpu::Gpu>,
    bytes: usize,
    budget: usize,
    pub pending: HashSet<Key>,
    pub failed: HashSet<(u64, usize)>,
    #[cfg(feature = "dx12-eval")]
    pub experiment: UploadStats,
}
pub enum Upload {
    Original(ColorImage),
    Screen(Encoding, Vec<u8>),
}
pub enum Texture {
    Original(TextureHandle),
    Solid(Color32),
    Screen(Arc<gpu::Image>),
}
impl Texture {
    pub fn byte_size(&self) -> usize {
        match self {
            Self::Original(t) => t.byte_size(),
            Self::Solid(_) => 4,
            Self::Screen(img) => img.encoding.bytes(img.size).unwrap(),
        }
    }
    pub fn draw(&self, painter: &Painter, rect: Rect) {
        match self {
            Self::Original(t) => {
                painter.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            Self::Solid(color) => {
                painter.rect_filled(rect, 0., *color);
            }
            Self::Screen(img) => img.draw(painter, rect),
        }
    }
    #[cfg(all(test, feature = "dx12-eval"))]
    fn id(&self) -> eframe::egui::TextureId {
        match self {
            Self::Original(t) => t.id(),
            _ => unreachable!(),
        }
    }
}

#[cfg(feature = "dx12-eval")]
#[derive(Default)]
pub struct UploadStats {
    pub reuse: bool,
    pub created: usize,
    pub rewritten: usize,
}

impl Cache {
    pub fn new() -> Self {
        Self {
            textures: LruCache::unbounded(),
            gpu: None,
            bytes: 0,
            budget: MIN_BUDGET,
            pending: HashSet::new(),
            failed: HashSet::new(),
            #[cfg(feature = "dx12-eval")]
            experiment: UploadStats::default(),
        }
    }
    #[allow(dead_code)] // Legacy comparison examples intentionally keep the original backend.
    pub fn enable_gpu(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) {
        self.gpu = Some(gpu::Gpu::new(device, queue, format));
    }
    pub fn compact(&self) -> bool {
        self.gpu.is_some()
    }
    pub fn get(&mut self, key: &Key) -> Option<&Texture> {
        self.textures.get(key)
    }
    // Size the working set from visible pixels and prefetch, not the whole
    // monitor. Avoid a repeated render/evict loop on high-DPI displays.
    pub fn set_working_set(&mut self, bytes: usize) {
        let floor = if self.compact() {
            2 * 1024 * 1024
        } else {
            MIN_BUDGET
        };
        self.budget = bytes.saturating_add(512 * 1024).clamp(floor, MAX_BUDGET);
        self.trim(0, [0; 2], None);
    }
    fn trim(
        &mut self,
        incoming: usize,
        size: [usize; 2],
        screen: Option<(u32, u32, u32, wgpu::TextureFormat)>,
    ) -> Option<Texture> {
        let mut recycle = None;
        #[cfg(feature = "dx12-eval")]
        let reuse = self.experiment.reuse;
        #[cfg(not(feature = "dx12-eval"))]
        let reuse = true;
        while self.bytes + incoming > self.budget
            || self.textures.len() + usize::from(incoming != 0) > 512
        {
            if let Some((key, old)) = self.textures.pop_lru() {
                self.bytes -= old.byte_size();
                if reuse && recycle.is_none() {
                    let matches = match (screen, &old) {
                        (Some((w, nh, ah, fmt)), Texture::Screen(img)) => {
                            img.reusable_for(w, nh, ah, fmt)
                        }
                        (None, Texture::Original(_)) => key.1.size.map(|n| n as usize) == size,
                        _ => false,
                    };
                    if matches {
                        recycle = Some(old);
                    }
                }
            } else {
                break;
            }
        }
        recycle
    }
    // Keep the previous full-page image visible as sharper tiles arrive.
    pub fn preview(
        &mut self,
        id: u64,
        page: usize,
        turns: u8,
        filter: pdf_core::Filter,
    ) -> Option<&Texture> {
        let key = self.textures.iter().find_map(|(&(doc, candidate), _)| {
            (doc == id
                && candidate.page == page
                && candidate.turns == turns
                && candidate.filter == filter
                && candidate.full == candidate.size)
                .then_some((doc, candidate))
        })?;
        // Reading through get promotes the preview. Otherwise the first
        // batch of high-resolution tiles can evict it before the last arrives.
        self.textures.get(&key)
    }
    pub fn store(&mut self, ctx: &Context, key: Key, reply: Upload) {
        let (enc, data) = match reply {
            Upload::Original(image) => return self.insert(ctx, key, image),
            Upload::Screen(enc, data) => (enc, data),
        };
        let size = key.1.size;
        let bytes = data.len();
        let screen = (enc != Encoding::Solid).then(|| gpu::texture_dims(size, enc, bytes));
        let old = self.trim(bytes, size.map(|n| n as usize), screen);
        let texture = if enc == Encoding::Solid {
            Texture::Solid(Color32::from_rgba_premultiplied(
                data[0], data[1], data[2], data[3],
            ))
        } else {
            let reuse = match old {
                Some(Texture::Screen(image)) => Some(image),
                _ => None,
            };
            Texture::Screen(self.gpu.as_ref().unwrap().upload(size, enc, &data, reuse))
        };
        self.bytes += bytes;
        if let Some(old) = self.textures.put(key, texture) {
            self.bytes -= old.byte_size();
        }
    }
    pub fn insert(&mut self, ctx: &Context, key: Key, image: ColorImage) {
        let bytes = image.pixels.len() * 4;
        let handle = if let Some(Texture::Original(mut old)) = self.trim(bytes, image.size, None) {
            // A full set() allocates a new GPU texture in egui-wgpu. A
            // same-size partial write preserves the texture and bind group.
            old.set_partial([0, 0], image, TextureOptions::LINEAR);
            #[cfg(feature = "dx12-eval")]
            {
                self.experiment.rewritten += 1;
            }
            old
        } else {
            #[cfg(feature = "dx12-eval")]
            {
                self.experiment.created += 1;
            }
            ctx.load_texture("PDF tile", image, TextureOptions::LINEAR)
        };
        self.bytes += bytes;
        if let Some(old) = self.textures.put(key, Texture::Original(handle)) {
            self.bytes -= old.byte_size();
        }
    }
    pub fn close(&mut self, id: u64) {
        self.pending.retain(|key| key.0 != id);
        self.failed.retain(|(doc, _)| *doc != id);
        let keys: Vec<_> = self
            .textures
            .iter()
            .filter(|(k, _)| k.0 == id)
            .map(|(k, _)| *k)
            .collect();
        for key in keys {
            if let Some(handle) = self.textures.pop(&key) {
                self.bytes -= handle.byte_size();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, RawInput};
    use pdf_core::Filter;

    #[cfg(feature = "dx12-eval")]
    #[test]
    fn only_rewrite_evicted_textures_of_identical_dimensions() {
        let ctx = Context::default();
        let mut cache = Cache::new();
        cache.experiment.reuse = true;
        cache.budget = 16;
        let key = |page, size| {
            (
                1,
                Tile {
                    page,
                    turns: 0,
                    filter: Filter::Original,
                    size,
                    full: size,
                    origin: [0; 2],
                },
            )
        };
        let image = |size| ColorImage::filled(size, Color32::WHITE);
        cache.insert(&ctx, key(0, [2, 2]), image([2, 2]));
        let original = cache.get(&key(0, [2, 2])).unwrap().id();
        let manager = ctx.tex_manager();
        drop(manager.write().take_delta());
        cache.insert(&ctx, key(1, [2, 2]), image([2, 2]));
        assert!(cache.get(&key(0, [2, 2])).is_none());
        assert_eq!(cache.get(&key(1, [2, 2])).unwrap().id(), original);
        let delta = manager.write().take_delta();
        assert!(delta.free.is_empty());
        assert_eq!(delta.set.len(), 1);
        assert_eq!(delta.set[0].1.pos, Some([0, 0]));
        cache.insert(&ctx, key(2, [1, 4]), image([1, 4]));
        assert_ne!(cache.get(&key(2, [1, 4])).unwrap().id(), original);
        assert_eq!(cache.experiment.created, 2);
        assert_eq!(cache.experiment.rewritten, 1);
        assert_eq!(cache.bytes, 16);
        cache.close(1);
        assert_eq!(cache.bytes, 0);
    }

    #[test]
    fn shrinking_cache_preserves_recent_textures_and_isolates_previews() {
        let mut cache = Cache::new();
        let ctx = Context::default();
        let key = |page| {
            (
                7,
                Tile {
                    page,
                    turns: 0,
                    filter: Filter::Original,
                    full: [512; 2],
                    size: [512; 2],
                    origin: [0; 2],
                },
            )
        };
        let _ = ctx.run(RawInput::default(), |ctx| {
            cache.set_working_set(12 * 1024 * 1024);
            for page in 0..10 {
                cache.insert(ctx, key(page), ColorImage::filled([512; 2], Color32::WHITE));
            }
            assert!(cache.get(&key(0)).is_some());
            cache.set_working_set(0);
            assert_eq!(cache.bytes, MIN_BUDGET);
            assert!(cache.get(&key(1)).is_none());
            assert!(cache.preview(7, 0, 0, Filter::Original).is_some());
            assert!(cache.preview(7, 0, 1, Filter::Original).is_none());
            assert!(cache.preview(7, 0, 0, Filter::Dark).is_none());
            assert!(cache.preview(8, 0, 0, Filter::Original).is_none());
            // The preview must still be resident while newer tiles fill the LRU.
            for page in 10..25 {
                assert!(cache.preview(7, 0, 0, Filter::Original).is_some());
                cache.insert(ctx, key(page), ColorImage::filled([512; 2], Color32::WHITE));
            }
            assert!(cache.preview(7, 0, 0, Filter::Original).is_some());
            cache.close(7);
            assert_eq!(cache.bytes, 0);
        });
    }
}
