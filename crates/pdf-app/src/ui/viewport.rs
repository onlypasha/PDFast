use crate::worker::Document;
use crate::{cache::Cache, worker::Worker};
use eframe::egui::*;
use pdf_core::{Filter, TILE, Tile, security::fits_bitmap};
use std::sync::Arc;

const GAP: f32 = 18.;
const LIMIT: usize = 2;

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Fit {
    Width,
    #[default]
    Page,
    Manual,
}

pub struct Reading {
    pub page: usize,
    pub field: String,
    pub focus: bool,
    pub fit: Fit,
    pub scale: f32,
    pub turns: u8,
    pub filter: Filter,
    pub(super) jump_to: Option<usize>,
    pub text: super::text::TextLayer,
    pub sidebar: super::sidebar::Sidebar,
    restore: Option<Vec2>,
    suspended: Option<Position>,
    offset: Vec2,
    layout: Layout,
    refine_at: f64,
    pub missing_pixels: bool,
    pub using_preview: bool,
}
impl Default for Reading {
    fn default() -> Self {
        Self {
            page: 0,
            field: "1".into(),
            focus: false,
            fit: Fit::Page,
            scale: 1.,
            turns: 0,
            filter: Filter::Original,
            jump_to: Some(0),
            text: Default::default(),
            sidebar: Default::default(),
            restore: None,
            suspended: None,
            offset: Vec2::ZERO,
            layout: Layout::default(),
            refine_at: 0.,
            missing_pixels: false,
            using_preview: false,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Position {
    pub page: usize,
    pub anchor: Vec2,
    pub turns: u8,
    pub zoom: Zoom,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Zoom {
    pub fit: Fit,
    pub scale: f32,
}

impl Reading {
    pub fn position(&self) -> Option<Position> {
        let rect = self.layout.pages.get(self.page)?;
        let anchor = vec2(
            (self.offset.x + self.layout.window.x * 0.5 - rect.left()) / rect.width(),
            (self.offset.y + GAP - rect.top()) / rect.height(),
        );
        Some(Position {
            page: self.page,
            anchor,
            turns: self.turns,
            zoom: Zoom {
                fit: self.fit,
                scale: self.scale,
            },
        })
    }
    pub fn suspend(&mut self) {
        self.suspended = self.position().or(self.suspended);
        self.layout = Layout::default();
        self.text.suspend();
        self.sidebar.suspend();
    }
    pub fn resume(&mut self, pos: Position, pages: usize) {
        let pos = self.suspended.take().unwrap_or(pos);
        self.turns = pos.turns;
        self.fit = pos.zoom.fit;
        if self.fit == Fit::Manual {
            self.scale = pos.zoom.scale;
        }
        self.jump(pos.page.min(pages - 1));
        if pos.page < pages {
            self.restore = Some(pos.anchor);
        }
    }
    pub fn jump(&mut self, page: usize) {
        self.restore = None;
        self.text.find.reveal = false;
        self.jump_to = Some(page);
        self.page = page;
    }
    pub fn zoom(&mut self, factor: f32) {
        self.fit = Fit::Manual;
        self.scale = (self.scale * factor).clamp(0.05, 8.);
    }
    pub fn actual(&mut self) {
        self.fit = Fit::Manual;
        self.scale = 1.;
    }
    pub fn rotate(&mut self) {
        self.turns = (self.turns + 1) % 4;
        self.jump(self.page);
    }
    pub fn fit_to(&mut self, fit: Fit) {
        self.fit = fit;
        self.jump(self.page);
    }
}

fn dimensions(size: Option<[f32; 2]>, turns: u8) -> Vec2 {
    let [w, h] = size.unwrap_or([595., 842.]);
    if turns % 2 == 1 {
        vec2(h, w)
    } else {
        vec2(w, h)
    }
}

#[derive(Default)]
struct Layout {
    scale: f32,
    turns: u8,
    window: Vec2,
    content: Vec2,
    pages: Vec<Rect>,
}

impl Layout {
    fn build(sizes: &[Option<[f32; 2]>], window: Vec2, scale: f32, turns: u8) -> Self {
        let mut width = window.x;
        let mut y = GAP;
        let mut pages = Vec::with_capacity(sizes.len());
        for &size in sizes {
            let size = dimensions(size, turns) * scale;
            width = width.max(size.x + 2. * GAP);
            pages.push(Rect::from_min_size(pos2(0., y), size));
            y += size.y + GAP;
        }
        for page in &mut pages {
            *page = page.translate(vec2((width - page.width()) / 2., 0.));
        }
        // Allow the last page to be the current page at small zoom levels.
        if let Some(last) = pages.last_mut() {
            if sizes.len() == 1 && y < window.y {
                *last = last.translate(vec2(0., (window.y - y) / 2.));
                y = window.y;
            } else {
                y = y.max(last.top() - GAP + window.y);
            }
        }
        Self {
            scale,
            turns,
            window,
            content: vec2(width, y.max(window.y)),
            pages,
        }
    }
    fn page_at(&self, y: f32) -> usize {
        self.pages
            .partition_point(|p| p.bottom() + GAP / 2. < y)
            .min(self.pages.len() - 1)
    }
    fn anchor(&self, next: &Self, point: Pos2) -> Pos2 {
        let idx = self.page_at(point.y);
        let old = self.pages[idx];
        let new = next.pages[idx];
        new.min + (point - old.min) * (next.scale / self.scale)
    }
}

fn tiles(
    page: usize,
    rect: Rect,
    clip: Rect,
    dpi: f32,
    (scale, turns, filter): (f32, u8, Filter),
) -> Vec<Tile> {
    let full = [rect.width(), rect.height()].map(|v| (v * dpi).round().max(1.) as u32);
    let mut tile = Tile {
        page,
        full,
        origin: [0, 0],
        size: full,
        filter,
        turns,
    };
    if scale <= 1.5 && fits_bitmap(full) {
        return vec![tile];
    }
    let bounds = rect.intersect(clip);
    if !bounds.is_positive() {
        return Vec::new();
    }
    let ratio = vec2(full[0] as f32, full[1] as f32) / rect.size();
    let start = (bounds.min - rect.min) * ratio;
    let end = (bounds.max - rect.min) * ratio;
    let range = |a: f32, b: f32, len: u32| {
        (a as u32 / TILE..(b.ceil() as u32).min(len).div_ceil(TILE)).map(|v| v * TILE)
    };
    let mut out = Vec::new();
    for y in range(start.y, end.y, full[1]) {
        for x in range(start.x, end.x, full[0]) {
            tile.origin = [x, y];
            tile.size = [TILE.min(full[0] - x), TILE.min(full[1] - y)];
            out.push(tile);
        }
    }
    out
}

fn tile_rect(rect: Rect, tile: Tile) -> Rect {
    let point = |[x, y]: [u32; 2]| {
        rect.min
            + rect.size()
                * vec2(
                    x as f32 / tile.full[0] as f32,
                    y as f32 / tile.full[1] as f32,
                )
    };
    let [x, y] = tile.origin;
    Rect::from_min_max(point([x, y]), point([x + tile.size[0], y + tile.size[1]]))
}

pub fn show(
    ui: &mut Ui,
    id: u64,
    doc: &Arc<Document>,
    view: &mut Reading,
    cache: &mut Cache,
    worker: &Worker,
) {
    let window = ui.available_size();
    let dpi = ui.ctx().pixels_per_point();
    let (factor, now) = ui.input(|i| (i.zoom_delta(), i.time));
    let mut anchor = window / 2.;
    if factor != 1. && ui.rect_contains_pointer(ui.max_rect()) {
        view.zoom(factor);
        // Move the page immediately. Wait for a gap in the wheel gesture
        // before allocating the exact-resolution textures for its endpoint.
        view.refine_at = now + 0.065;
        if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
            anchor = p - ui.min_rect().min;
        }
    }
    let previewing = now < view.refine_at;
    if previewing {
        ui.ctx()
            .request_repaint_after_secs((view.refine_at - now) as f32);
    }
    let size = dimensions(doc.sizes[view.page], view.turns);
    let fit = (window - Vec2::splat(2. * GAP)) / size;
    if view.fit != Fit::Manual && (view.jump_to.is_some() || window != view.layout.window) {
        view.scale = if view.fit == Fit::Width {
            fit.x
        } else {
            fit.x.min(fit.y)
        }
        .clamp(0.001, 8.);
    }
    let mut scroll = ScrollArea::both()
        .id_salt(id)
        .auto_shrink(false)
        .scroll_source(scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        });
    if view.layout.window != window
        || view.layout.scale != view.scale
        || view.layout.turns != view.turns
    {
        let next = Layout::build(&doc.sizes, window, view.scale, view.turns);
        if view.jump_to.is_none() && !view.layout.pages.is_empty() {
            let target = view.layout.anchor(&next, (view.offset + anchor).to_pos2()) - anchor;
            scroll = scroll.scroll_offset(target.to_vec2().max(Vec2::ZERO));
        }
        view.layout = next;
    }
    let layout = &view.layout;
    if let Some(page) = view.jump_to.take() {
        let mut offset = vec2(
            (layout.content.x - window.x) / 2.,
            (layout.pages[page].top() - GAP).min(layout.content.y - window.y),
        );
        if let Some(fraction) = view.restore.take() {
            let rect = layout.pages[page];
            let point = rect.min + fraction * rect.size();
            offset = (point - vec2(window.x * 0.5, GAP))
                .to_vec2()
                .min(layout.content - window);
        }
        if view.text.find.reveal
            && let Some(size) = doc.sizes[page]
        {
            view.text.request(id, page, doc, worker);
            if let Some(target) = view.text.target(page, size, layout.pages[page], view.turns) {
                offset = target.to_vec2() - window * 0.5;
                offset.y = offset.y.max(layout.pages[page].top() - GAP);
            }
        }
        scroll = scroll.scroll_offset(offset.max(Vec2::ZERO));
    }
    let mut missing_pixels = false;
    let mut using_preview = false;
    let output = scroll.show_viewport(ui, |ui, visible| {
        ui.set_min_size(layout.content);
        let painter = ui.painter();
        let origin = ui.min_rect().min.to_vec2();
        let first = layout.page_at(visible.top());
        let last = layout.page_at(visible.bottom());
        let mut requests = Vec::new();
        let mut working_set = 0;
        let mut render_limit = LIMIT;
        // Visible pages have priority. Warm only the adjacent edge on a tiled page.
        let neighbors = [
            first.checked_sub(1),
            (last + 1 < layout.pages.len()).then_some(last + 1),
        ];
        for page in (first..=last).chain(neighbors.into_iter().flatten()) {
            let rect = layout.pages[page];
            let screen = rect.translate(origin);
            let on_screen = rect.intersect(visible).is_positive();
            let failed = doc.sizes[page].is_none() || cache.failed.contains(&(id, page));
            if on_screen {
                painter.rect_filled(
                    screen.translate(vec2(0., 2.)).expand(1.),
                    2,
                    Color32::from_black_alpha(22),
                );
                let paper = match view.filter {
                    Filter::Dark => Color32::from_rgb(29, 31, 36),
                    Filter::Sepia => Color32::from_rgb(249, 238, 211),
                    _ => Color32::WHITE,
                };
                painter.rect_filled(screen, 0, paper);
                if failed {
                    painter.text(
                        screen.intersect(ui.clip_rect()).center(),
                        Align2::CENTER_CENTER,
                        format!(
                            "Page {} unavailable (invalid or over the resource limit)",
                            page + 1
                        ),
                        FontId::proportional(15.),
                        Color32::GRAY,
                    );
                }
            }
            if failed {
                missing_pixels |= on_screen;
                continue;
            }
            if on_screen
                && let Some(size) = doc.sizes[page]
                && (page - first < 3 || last - first < 4 || ui.rect_contains_pointer(screen))
            {
                view.text.request(id, page, doc, worker);
                view.text.interact(ui, page, screen, size, view.turns);
            }
            let graphics = doc.has_external_graphics(page);
            if graphics {
                // Bound outstanding image decodes even when a worker has
                // already finished a tile that has not been uploaded yet.
                render_limit = 1;
            }
            // Scan tiles decode serially. Give the worker enough lead to
            // complete a row before it crosses the viewport boundary.
            let scan_tiles = graphics && view.scale > 1.5;
            let clip = if on_screen {
                visible.expand2(vec2(0., if scan_tiles { 256. } else { 64. }))
            } else {
                // Warm a nearby edge. Keeping two additional full pages
                // resident mid-scroll costs more than the visible pages.
                let margin = if scan_tiles {
                    320.
                } else if view.scale > 1.5 {
                    128.
                } else {
                    224.
                };
                if !visible.expand2(vec2(0., margin)).intersects(rect) {
                    continue;
                }
                let y = if page < first {
                    rect.bottom() - 1.
                } else {
                    rect.top()
                };
                Rect::from_min_size(pos2(visible.left(), y), vec2(visible.width(), 1.))
            };
            let batch = if previewing {
                if !on_screen {
                    continue;
                }
                using_preview = true;
                if let Some(texture) = cache.preview(id, page, view.turns, view.filter) {
                    texture.draw(painter, screen);
                    if let Some(size) = doc.sizes[page] {
                        view.text.paint(painter, page, screen, size, view.turns);
                    }
                    continue;
                }
                // Starting from a tiled view may leave no full-page preview.
                // A fixed-size fallback stays useful through the entire gesture.
                let dim = dimensions(doc.sizes[page], view.turns);
                let scale = 800. / dim.max_elem();
                let full = [dim.x, dim.y].map(|v| (v * scale).round().max(1.) as u32);
                vec![Tile {
                    size: full,
                    full,
                    page,
                    turns: view.turns,
                    filter: view.filter,
                    origin: [0; 2],
                }]
            } else {
                tiles(page, rect, clip, dpi, (view.scale, view.turns, view.filter))
            };
            if on_screen
                && batch.iter().any(|t| {
                    tile_rect(rect, *t).intersects(visible) && cache.get(&(id, *t)).is_none()
                })
            {
                if let Some(texture) = cache.preview(id, page, view.turns, view.filter) {
                    using_preview = true;
                    working_set += texture.byte_size();
                    texture.draw(painter, screen);
                } else if let Some(thumbnail) = view.sidebar.fallback(page, view.turns, view.filter)
                {
                    // Reuse an existing page preview while sharper tiles arrive.
                    using_preview = true;
                    painter.image(
                        thumbnail.id(),
                        screen,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                } else {
                    missing_pixels = true;
                }
            }
            for tile in batch {
                let key = (id, tile);
                if let Some(texture) = cache.get(&key) {
                    working_set += texture.byte_size();
                    if on_screen {
                        let dest = tile_rect(screen, tile);
                        texture.draw(painter, dest);
                    }
                } else {
                    working_set += tile.size[0] as usize * tile.size[1] as usize * 4;
                    if requests.len() + cache.pending.len() < render_limit
                        && !cache.pending.contains(&key)
                    {
                        requests.push(key);
                    }
                }
            }
            if on_screen && let Some(size) = doc.sizes[page] {
                view.text.paint(painter, page, screen, size, view.turns);
            }
        }
        view.text.end_frame(ui);
        if !previewing {
            cache.set_working_set(working_set);
        }
        for key in requests {
            if cache.pending.insert(key) {
                worker.render(key, doc.clone(), cache.compact());
            }
        }
        layout.page_at(visible.top() + visible.height().min(layout.pages[first].height()) * 0.35)
    });
    view.offset = output.state.offset;
    view.missing_pixels = missing_pixels;
    view.using_preview = using_preview;
    if output.inner != view.page {
        view.page = output.inner;
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_page_until_150_percent_then_visible_tiles_only() {
        let view = Reading {
            scale: 1.5,
            ..Default::default()
        };
        let page = Rect::from_min_size(pos2(10., 20.), vec2(1100., 1300.));
        let clip = Rect::from_min_size(pos2(1010., 1050.), vec2(100., 270.));
        let whole = tiles(2, page, clip, 1., (view.scale, view.turns, view.filter));
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0].size, [1100, 1300]);
        let view = Reading {
            scale: 1.51,
            ..view
        };
        let batch = tiles(2, page, clip, 1., (view.scale, view.turns, view.filter));
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].origin, [512, 1024]);
        assert_eq!(batch[1].origin, [1024, 1024]);
        assert_eq!(batch[1].size, [76, 276]);
        assert_eq!(
            tile_rect(page, batch[0]).right(),
            tile_rect(page, batch[1]).left()
        );
        assert_eq!(tile_rect(page, batch[1]).max, page.max);
    }

    #[test]
    fn high_dpi_uses_physical_pixels_and_caps_full_page_allocations() {
        let page = Rect::from_min_size(Pos2::ZERO, vec2(1500., 2000.));
        let clip = Rect::from_min_size(pos2(256., 256.), Vec2::splat(256.));
        let batch = tiles(0, page, clip, 2., (1., 0, Filter::Original));
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].origin, [512, 512]);
        assert_eq!(batch[0].size, [512, 512]);
        assert_eq!(tile_rect(page, batch[0]), clip);
    }

    #[test]
    fn zoom_retains_pointer_position_on_mixed_pages() {
        let sizes = [Some([600., 800.]), Some([900., 500.]), None];
        let layout = Layout::build(&sizes, vec2(1000., 720.), 1., 0);
        let next = Layout::build(&sizes, vec2(1000., 720.), 2., 0);
        let point = layout.pages[1].min + vec2(150., 200.);
        assert_eq!(
            layout.anchor(&next, point),
            next.pages[1].min + vec2(300., 400.)
        );
        assert_eq!(next.page_at(next.pages[2].center().y), 2);
    }

    #[test]
    fn final_page_is_reachable_when_zoomed_out() {
        let layout = Layout::build(&[Some([600., 800.]); 12], vec2(1000., 720.), 0.1, 1);
        let end = layout.content.y - layout.window.y;
        assert_eq!(layout.page_at(end + GAP), 11);
        assert_eq!(layout.pages[11].size(), vec2(80., 60.));
    }
}
