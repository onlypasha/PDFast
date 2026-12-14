use super::{Palette, viewport::Reading};
use crate::worker::Document;
use crate::worker::Worker;
use eframe::egui::*;
use lru::LruCache;
use pdf_core::{Bookmark, Filter, Tile};
use std::{num::NonZeroUsize, sync::Arc};

pub struct Sidebar {
    pub open: bool,
    contents: bool,
    pub outline: Option<Vec<Bookmark>>,
    loading: bool,
    tiles: LruCache<Tile, Option<TextureHandle>>,
    pending: Option<Tile>,
    follow: Option<usize>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            open: false,
            contents: false,
            outline: None,
            loading: false,
            tiles: LruCache::new(NonZeroUsize::new(12).unwrap()),
            pending: None,
            follow: None,
        }
    }
}

impl Sidebar {
    pub fn fallback(&self, page: usize, turns: u8, filter: Filter) -> Option<&TextureHandle> {
        self.tiles.iter().find_map(|(tile, image)| {
            (tile.page == page && tile.turns == turns && tile.filter == filter)
                .then_some(image.as_ref())
                .flatten()
        })
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.release();
        }
    }
    pub fn release(&mut self) {
        self.tiles.clear();
        self.follow = None;
    }
    pub fn suspend(&mut self) {
        self.release();
        self.pending = None;
        self.loading = false;
        self.outline = None;
    }
    pub fn receive(&mut self, ctx: &Context, tile: Tile, image: Option<ColorImage>) {
        self.pending = None;
        if self.open && !self.contents {
            self.tiles.put(
                tile,
                image.map(|i| ctx.load_texture("Page preview", i, TextureOptions::LINEAR)),
            );
        }
    }
}

pub fn show(
    ctx: &Context,
    p: Palette,
    id: u64,
    doc: &Arc<Document>,
    view: &mut Reading,
    worker: &Worker,
) {
    let s = &mut view.sidebar;
    if !s.open {
        return;
    }
    let mut jump = None;
    SidePanel::left("navigation")
        .default_width(208.)
        .width_range(180. ..=280.)
        .frame(
            Frame::NONE
                .fill(p.base)
                .inner_margin(Margin::symmetric(10, 10)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                let width = (ui.available_width() - 3.) / 2.;
                for (contents, label) in [(false, "Pages"), (true, "Contents")] {
                    let active = s.contents == contents;
                    let button = Button::new(RichText::new(label).color(if active {
                        p.accent
                    } else {
                        p.secondary
                    }))
                    .fill(if active {
                        p.field
                    } else {
                        Color32::TRANSPARENT
                    })
                    .corner_radius(7);
                    if ui.add_sized([width, 29.], button).clicked() && !active {
                        s.contents = contents;
                        s.release();
                    }
                }
            });
            ui.add_space(9.);
            if s.contents {
                if !s.loading && s.outline.is_none() {
                    worker.outline(id, doc.clone());
                    s.loading = true;
                }
                let Some(items) = s.outline.as_ref() else {
                    ui.spinner();
                    return;
                };
                if items.is_empty() {
                    ui.label(RichText::new("No bookmarks in this PDF").color(p.secondary));
                    return;
                }
                let active = items
                    .iter()
                    .rposition(|b| b.page.is_some_and(|n| n <= view.page));
                ScrollArea::vertical().id_salt((id, "outline")).show_rows(
                    ui,
                    29.,
                    items.len(),
                    |ui, range| {
                        for i in range {
                            let b = &items[i];
                            ui.horizontal(|ui| {
                                ui.add_space((b.depth.min(5) * 11) as f32);
                                let color = if active == Some(i) { p.accent } else { p.ink };
                                let label = Button::new(RichText::new(&b.title).color(color))
                                    .shortcut_text(
                                        b.page.map(|n| (n + 1).to_string()).unwrap_or_default(),
                                    )
                                    .truncate()
                                    .fill(if active == Some(i) {
                                        p.field
                                    } else {
                                        Color32::TRANSPARENT
                                    });
                                let width = ui.available_width();
                                let r = ui
                                    .add_enabled_ui(b.page.is_some(), |ui| {
                                        ui.add_sized([width, 29.], label)
                                    })
                                    .inner;
                                if r.on_hover_text(&b.title).clicked() {
                                    jump = b.page;
                                }
                            });
                        }
                    },
                );
                return;
            }
            let mut area = ScrollArea::vertical()
                .id_salt((id, "pages"))
                .auto_shrink(false);
            if s.follow != Some(view.page) {
                let row = 160. + ui.spacing().item_spacing.y;
                area = area.vertical_scroll_offset(
                    ((view.page as f32 + 0.5) * row - ui.available_height() / 2.).max(0.),
                );
                s.follow = Some(view.page);
            }
            area.show_rows(ui, 160., doc.sizes.len(), |ui, range| {
                for page in range {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 160.), Sense::click());
                    if response.clicked() {
                        jump = Some(page);
                    }
                    let active = page == view.page;
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 9, p.hover);
                    }
                    let Some([w, h]) = doc.sizes[page] else {
                        continue;
                    };
                    let (w, h) = if view.turns.is_multiple_of(2) {
                        (w, h)
                    } else {
                        (h, w)
                    };
                    let factor = (116. / w).min(124. / h);
                    let size = vec2(w, h) * factor;
                    let target = Rect::from_center_size(rect.center() - vec2(0., 10.), size);
                    let full = [size.x, size.y].map(|n| (n * 1.25).round().max(1.) as u32);
                    let tile = Tile {
                        page,
                        turns: view.turns,
                        filter: Filter::Original,
                        origin: [0; 2],
                        full,
                        size: full,
                    };
                    let painter = ui.painter();
                    painter.rect_filled(target, 2, Color32::WHITE);
                    if let Some(image) = s.tiles.get(&tile) {
                        if let Some(texture) = image {
                            painter.image(
                                texture.id(),
                                target,
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        }
                    } else if s.pending.is_none() && ui.is_rect_visible(rect) {
                        s.pending = Some(tile);
                        worker.preview(id, tile, doc.clone());
                    }
                    painter.rect_stroke(
                        target.expand(2.),
                        3,
                        Stroke::new(
                            if active { 2_f32 } else { 1_f32 },
                            if active { p.accent } else { p.hover },
                        ),
                        StrokeKind::Outside,
                    );
                    painter.text(
                        rect.center_bottom() - vec2(0., 11.),
                        Align2::CENTER_CENTER,
                        (page + 1).to_string(),
                        FontId::proportional(13.),
                        if active { p.accent } else { p.secondary },
                    );
                    response.on_hover_cursor(CursorIcon::PointingHand);
                }
            });
        });
    if let Some(page) = jump {
        view.jump(page);
    }
}
