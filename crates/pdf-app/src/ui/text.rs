use super::{Palette, icons::Icon, toolbar::icon, viewport::Reading};
use crate::worker::Document;
use crate::worker::Worker;
use eframe::egui::*;
use lru::LruCache;
use pdf_core::{PageText, Position, SearchResults};
use std::{collections::HashSet, num::NonZeroUsize, sync::Arc};

const PAGE_LIMIT: usize = 4;

pub struct TextLayer {
    pages: LruCache<usize, Box<PageText>>,
    pending: HashSet<usize>,
    selection: Option<(Position, Position)>,
    dragging: bool,
    pub find: Find,
}

#[derive(Default)]
pub struct Find {
    pub open: bool,
    focus: bool,
    pub query: String,
    pub generation: usize,
    token: Option<Arc<()>>,
    deadline: Option<f64>,
    pub results: SearchResults,
    pub current: usize,
    resume_hit: Option<usize>,
    pub reveal: bool,
}

impl Default for TextLayer {
    fn default() -> Self {
        Self {
            pages: LruCache::new(NonZeroUsize::new(PAGE_LIMIT).unwrap()),
            pending: HashSet::new(),
            selection: None,
            dragging: false,
            find: Find::default(),
        }
    }
}
impl Find {
    pub fn show(&mut self) {
        self.open = true;
        self.focus = true;
    }
    fn reset(&mut self) {
        self.resume_hit = None;
        self.generation += 1;
        self.token = None;
        self.results = SearchResults::default();
        self.current = 0;
        self.reveal = false;
        self.deadline = None;
    }
    pub fn close(&mut self) {
        self.reset();
        self.focus = false;
        self.open = false;
    }
    pub fn receive(&mut self, generation: usize, results: SearchResults) {
        if generation == self.generation && self.open {
            self.token = None;
            self.results = results;
            let previous = self.resume_hit.take();
            self.current = previous
                .unwrap_or(0)
                .min(self.results.hits.len().saturating_sub(1));
            self.reveal = previous.is_none() && !self.results.hits.is_empty();
        }
    }
    pub fn navigate(&mut self, backwards: bool) {
        let n = self.results.hits.len();
        if n > 0 {
            self.current = if backwards {
                (self.current + n - 1) % n
            } else {
                (self.current + 1) % n
            };
            self.reveal = true;
        }
    }
}

pub fn bar(
    ctx: &Context,
    p: Palette,
    id: u64,
    doc: &Arc<Document>,
    view: &mut Reading,
    worker: &Worker,
) {
    let find = &mut view.text.find;
    if !find.open {
        return;
    }
    let field_id = Id::new(("find", id));
    let now = ctx.input(|i| i.time);
    let mut close = false;
    let enter = ctx.memory(|m| m.has_focus(field_id))
        && ctx.input_mut(|i| {
            let back = i.consume_key(Modifiers::SHIFT, Key::Enter);
            if back || i.consume_key(Modifiers::NONE, Key::Enter) {
                if find.deadline.is_none() {
                    find.navigate(back);
                }
                true
            } else {
                false
            }
        });
    TopBottomPanel::top("find_bar")
        .frame(
            Frame::NONE
                .fill(p.base)
                .inner_margin(Margin::symmetric(14, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(32.);
                ui.spacing_mut().item_spacing.x = 4.;
                ui.add_space((ui.available_width() - 500.).max(0.));
                let response = Frame::NONE
                    .corner_radius(8)
                    .fill(p.field)
                    .inner_margin(Margin::symmetric(9, 5))
                    .stroke(Stroke::new(
                        1_f32,
                        if find.focus || ctx.memory(|m| m.has_focus(field_id)) {
                            p.accent
                        } else {
                            Color32::TRANSPARENT
                        },
                    ))
                    .show(ui, |ui| {
                        TextEdit::singleline(&mut find.query)
                            .hint_text("Find in document")
                            .id(field_id)
                            .char_limit(256)
                            .frame(false)
                            .desired_width(220.)
                            .show(ui)
                    })
                    .inner;
                if std::mem::take(&mut find.focus) {
                    response.response.request_focus();
                    let mut state = response.state;
                    state.cursor.set_char_range(Some(text::CCursorRange::two(
                        text::CCursor::new(0),
                        text::CCursor::new(find.query.chars().count()),
                    )));
                    state.store(ctx, field_id);
                    if !find.query.trim().is_empty()
                        && find.results.hits.is_empty()
                        && find.token.is_none()
                    {
                        find.deadline = Some(now);
                    }
                }
                if response.response.changed() {
                    find.reset();
                    if !find.query.trim().is_empty() {
                        find.deadline = Some(now + 0.12);
                    }
                }
                if let Some(t) = find.deadline {
                    if now >= t || enter {
                        let token = Arc::new(());
                        worker.search(
                            id,
                            doc.clone(),
                            find.query.clone(),
                            find.generation,
                            Arc::downgrade(&token),
                        );
                        find.token = Some(token);
                        find.deadline = None;
                    } else {
                        ctx.request_repaint_after_secs((t - now) as f32);
                    }
                }
                let n = find.results.hits.len();
                let status = if find.query.trim().is_empty() {
                    String::new()
                } else if find.token.is_some() || find.deadline.is_some() {
                    "Searching…".into()
                } else if n > 0 {
                    format!(
                        "{} of {}{}",
                        find.current + 1,
                        n,
                        if find.results.incomplete { "+" } else { "" }
                    )
                } else if find.results.incomplete {
                    "Partial search".into()
                } else if !find.results.has_text {
                    "No text layer".into()
                } else {
                    "No matches".into()
                };
                ui.add_sized(
                    [122., 28.],
                    Label::new(RichText::new(status).size(13.).color(p.secondary)).truncate(),
                );
                ui.add_enabled_ui(n > 0, |ui| {
                    if icon(ui, p, Icon::Up, "Previous match  ·  Shift+Enter", false).clicked() {
                        find.navigate(true);
                    }
                    if icon(ui, p, Icon::Down, "Next match  ·  Enter", false).clicked() {
                        find.navigate(false);
                    }
                });
                close = icon(ui, p, Icon::Close, "Close search  ·  Esc", false).clicked();
            });
        });
    if close {
        find.close();
    }
    if find.reveal
        && let Some(hit) = find.results.hits.get(find.current)
    {
        view.page = hit.page;
        view.jump_to = Some(hit.page);
    }
}

fn rotate([x, y]: [f32; 2], turns: u8) -> [f32; 2] {
    match turns % 4 {
        1 => [1. - y, x],
        2 => [1. - x, 1. - y],
        3 => [y, 1. - x],
        _ => [x, y],
    }
}

fn screen_box(bounds: [f32; 4], size: [f32; 2], rect: Rect, turns: u8) -> Rect {
    let point = |x: f32, y: f32| {
        let [u, v] = rotate([x / size[0], y / size[1]], turns);
        rect.min + rect.size() * vec2(u, v)
    };
    let [x, y, r, b] = bounds;
    Rect::from_two_pos(point(x, y), point(r, b))
}

impl TextLayer {
    pub fn suspend(&mut self) {
        self.release();
        self.pending.clear();
        self.clear();
        let find = &mut self.find;
        let hit = find.current;
        find.reset();
        if find.open && !find.query.trim().is_empty() {
            // Rebuild search data against the reopened file without moving
            // the reader back to the first match.
            find.resume_hit = Some(hit);
            find.deadline = Some(0.);
        }
    }
    pub fn receive(&mut self, page: usize, text: Box<PageText>) {
        self.pending.remove(&page);
        self.pages.put(page, text);
    }
    pub fn release(&mut self) {
        self.pages.clear();
        self.dragging = false;
    }
    pub fn clear(&mut self) {
        self.selection = None;
        self.dragging = false;
    }
    pub fn copy(&self, ctx: &Context, id: u64, doc: &Arc<Document>, worker: &Worker) {
        if let Some((a, b)) = self.selection
            && a != b
        {
            let (first, last) = (a.min(b), a.max(b));
            if first.page == last.page
                && let Some(text) = self.pages.peek(&first.page)
            {
                ctx.copy_text(text.slice(first.page, first, last).to_owned());
            } else {
                worker.copy(id, doc.clone(), first, last);
            }
        }
    }
    pub fn target(&mut self, page: usize, size: [f32; 2], rect: Rect, turns: u8) -> Option<Pos2> {
        if !self.find.reveal {
            return None;
        }
        let hit = self.find.results.hits.get(self.find.current)?;
        if hit.page != page {
            return None;
        }
        let text = self.pages.peek(&page)?;
        self.find.reveal = false;
        text.boxes(hit.bytes.clone())
            .next()
            .map(|b| screen_box(b, size, rect, turns).center())
    }

    pub fn request(&mut self, id: u64, page: usize, doc: &Arc<Document>, worker: &Worker) {
        if !self.pages.contains(&page) && self.pending.len() < 2 && self.pending.insert(page) {
            worker.text(id, page, doc.clone());
        }
    }

    pub fn interact(&mut self, ui: &Ui, page: usize, screen: Rect, size: [f32; 2], turns: u8) {
        let (pointer, down, pressed, released) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
            )
        });
        let Some(point) = pointer else {
            return;
        };
        if !screen.contains(point) || !ui.rect_contains_pointer(screen) {
            return;
        }
        if pressed {
            self.clear();
        }
        let Some(text) = self.pages.get(&page) else {
            return;
        };
        let uv = (point - screen.min) / screen.size();
        let [x, y] = rotate([uv.x, uv.y], (4 - turns) % 4);
        let byte = text.caret([x * size[0], y * size[1]], self.dragging);
        if let Some(byte) = byte {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
            let pos = Position { page, byte };
            if pressed {
                self.selection = Some((pos, pos));
                self.dragging = true;
            }
            if self.dragging
                && (down || released)
                && let Some((_, end)) = &mut self.selection
            {
                *end = pos;
            }
        }
    }
    pub fn end_frame(&mut self, ui: &Ui) {
        if !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = false;
        } else if self.dragging
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            let clip = ui.clip_rect();
            let speed = (clip.top() + 24. - pos.y).max(0.) - (pos.y - clip.bottom() + 24.).max(0.);
            if speed != 0. {
                ui.scroll_with_delta(vec2(0., speed.clamp(-18., 18.)));
                ui.ctx().request_repaint();
            }
        }
    }
    pub fn paint(&self, p: &Painter, page: usize, screen: Rect, size: [f32; 2], turns: u8) {
        let Some(text) = self.pages.peek(&page) else {
            return;
        };
        let paint = |range: std::ops::Range<usize>, color: Color32| {
            let mut row: Option<Rect> = None;
            for b in text.boxes(range) {
                let r = screen_box(b, size, screen, turns);
                if !p.clip_rect().intersects(r) {
                    continue;
                }
                if let Some(prev) = row {
                    let same = if turns.is_multiple_of(2) {
                        (prev.center().y - r.center().y).abs() < r.height() * 0.25
                    } else {
                        (prev.center().x - r.center().x).abs() < r.width() * 0.25
                    };
                    if same && prev.expand(2.).intersects(r) {
                        row = Some(prev.union(r));
                        continue;
                    }
                    p.rect_filled(prev, 2, color);
                }
                row = Some(r);
            }
            if let Some(r) = row {
                p.rect_filled(r, 2, color);
            }
        };
        let hits = &self.find.results.hits;
        let first = hits.partition_point(|h| h.page < page);
        for (i, h) in hits[first..]
            .iter()
            .take_while(|h| h.page == page)
            .enumerate()
        {
            paint(
                h.bytes.clone(),
                if first + i == self.find.current {
                    Color32::from_rgba_unmultiplied(255, 141, 22, 140)
                } else {
                    Color32::from_rgba_unmultiplied(255, 215, 38, 90)
                },
            );
        }
        if let Some((a, b)) = self.selection
            && a != b
        {
            let (first, last) = (a.min(b), a.max(b));
            if (first.page..=last.page).contains(&page) {
                let start = if first.page == page { first.byte } else { 0 };
                let end = if last.page == page {
                    last.byte
                } else {
                    text.text.len()
                };
                paint(
                    start..end,
                    Color32::from_rgba_unmultiplied(48, 142, 255, 105),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_core::Hit;

    #[test]
    fn stale_query_cannot_reset_new_results_and_navigation_wraps() {
        let mut find = Find::default();
        find.show();
        let stale = find.generation;
        find.reset();
        let hits = vec![
            Hit {
                page: 0,
                bytes: 0..1,
            },
            Hit {
                page: 9,
                bytes: 5..6,
            },
        ];
        find.receive(
            find.generation,
            SearchResults {
                hits,
                has_text: true,
                incomplete: false,
            },
        );
        find.navigate(true);
        assert_eq!(find.current, 1);
        find.receive(stale, SearchResults::default());
        assert_eq!(find.results.hits.len(), 2);
        find.navigate(false);
        assert_eq!(find.current, 0);
        find.close();
        assert!(find.results.hits.is_empty());
    }

    #[test]
    fn selection_coordinates_round_trip_for_every_rotation() {
        for turns in 0..4 {
            let rect = Rect::from_min_size(pos2(33., 61.), vec2(901., 533.));
            let region = screen_box([120., 50., 180., 100.], [600., 750.], rect, turns);
            let uv = (region.center() - rect.min) / rect.size();
            let [x, y] = rotate([uv.x, uv.y], (4 - turns) % 4);
            assert!((x - 0.25).abs() < 1e-5 && (y - 0.1).abs() < 1e-5);
        }
    }
}
