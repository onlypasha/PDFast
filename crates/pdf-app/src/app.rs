use crate::worker::Document;
#[cfg(windows)]
mod printing;
pub mod profile;
#[cfg(all(windows, target_arch = "x86_64"))]
pub mod update;
use crate::{
    cache::Cache,
    ui::{self, viewport::Reading},
    worker::{Reply, Worker},
};
use eframe::egui::*;
use pdf_core::OpenError;
use std::{path::PathBuf, sync::Arc};

pub enum State {
    // Keep only the path and reading controls until this tab is visible.
    Dormant,
    Loading,
    Password {
        input: String,
        wrong: bool,
        focus: bool,
    },
    Error(&'static str),
    Ready(Arc<Document>),
}

pub struct Tab {
    pub id: u64,
    pub path: PathBuf,
    pub state: State,
    pub view: Reading,
    // Keep a successfully unlocked worker alive without storing its password.
    unlocked: bool,
}
impl Tab {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

pub struct App {
    pub tabs: Vec<Tab>,
    pub active: usize,
    next_id: u64,
    worker: Worker,
    pub(crate) cache: Cache,
    choosing: bool,
    pub dark: bool,
    pub profile: profile::Profile,
    pub notice: Option<&'static str>,
    pub fullscreen: bool,
    #[cfg(windows)]
    printing: Option<printing::Job>,
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub updater: Option<update::Updater>,
}

impl App {
    pub fn new(ctx: &Context) -> Self {
        ui::setup(ctx);
        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 0,
            worker: Worker::new(ctx),
            cache: Cache::new(),
            choosing: false,
            profile: Default::default(),
            notice: None,
            fullscreen: false,
            #[cfg(windows)]
            printing: None,
            #[cfg(all(windows, target_arch = "x86_64"))]
            updater: None,
            dark: ctx.style().visuals.dark_mode,
        };
        for arg in std::env::args_os().skip(1).filter(|a| a != "--benchmark") {
            app.add(arg.into());
        }
        app
    }
    pub fn choose(&mut self) {
        if !self.choosing {
            self.choosing = true;
            self.worker.pick();
        }
    }
    pub fn add(&mut self, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        if let Some(index) = self.tabs.iter().position(|t| t.path == path) {
            if matches!(self.tabs[index].state, State::Error(_)) {
                self.close(index);
            } else {
                self.active = index;
                if matches!(self.tabs[index].state, State::Ready(_)) {
                    self.profile.opened(&path);
                }
                return;
            }
        }
        if self.tabs.len() >= 8 {
            self.notice = Some("Up to 8 PDFs can be open. Close a tab to continue.");
            return;
        }
        self.next_id += 1;
        self.active = self.tabs.len();
        self.tabs.push(Tab {
            id: self.next_id,
            path,
            state: State::Dormant,
            view: Reading::default(),
            unlocked: false,
        });
    }
    fn activate(&mut self) {
        // Process the final selection once per frame, including multi-file
        // launches. Reopening always runs through the normal worker limits.
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if i == self.active || tab.unlocked || !matches!(tab.state, State::Ready(_)) {
                continue;
            }
            #[cfg(windows)]
            if self.printing.as_ref().is_some_and(|job| job.tab == tab.id) {
                continue;
            }
            self.cache.close(tab.id);
            tab.view.suspend();
            tab.state = State::Dormant;
            // A rendering, search or outline reply can still be in flight.
            self.next_id += 1;
            tab.id = self.next_id;
        }
        if let Some(tab) = self.tabs.get_mut(self.active)
            && matches!(tab.state, State::Dormant)
        {
            self.worker.open(tab.id, tab.path.clone(), String::new());
            tab.state = State::Loading;
        }
    }
    pub fn close(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(index);
        self.cache.close(removed.id);
        if self.active > index || self.active == self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
    }
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return;
        }
        let active = self.tabs[self.active].id;
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self.tabs.iter().position(|t| t.id == active).unwrap();
    }
    pub fn fullscreen(&mut self, ctx: &Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
    }
    #[cfg(windows)]
    pub fn measure_print(&self) {
        if let Some(tab) = self.tabs.get(self.active)
            && let State::Ready(doc) = &tab.state
        {
            printing::measure(doc.clone(), self.worker.image_decode.clone());
        }
    }
    #[cfg(windows)]
    pub fn can_print(&self) -> bool {
        self.printing.is_none()
            && self
                .tabs
                .get(self.active)
                .is_some_and(|t| matches!(t.state, State::Ready(_)))
    }
    #[cfg(windows)]
    pub fn print(&mut self, ctx: &Context) {
        if !self.can_print() {
            return;
        }
        let tab = &self.tabs[self.active];
        if let State::Ready(doc) = &tab.state {
            self.notice = None;
            match printing::Job::launch(
                ctx.clone(),
                tab.id,
                doc.clone(),
                tab.name(),
                tab.view.page,
                tab.view.turns,
                self.worker.image_decode.clone(),
            ) {
                Ok(job) => self.printing = Some(job),
                Err(message) => self.notice = Some(message),
            }
        }
    }
    fn status(&mut self, ctx: &Context, p: ui::Palette) {
        #[cfg(windows)]
        if let Some(job) = &self.printing {
            if job.done() {
                self.notice = self.printing.take().map(printing::Job::outcome);
            } else {
                if ctx.input(|i| i.viewport().close_requested()) {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                ctx.request_repaint_after_secs(0.15);
                let page = job.page();
                TopBottomPanel::bottom("printing")
                    .frame(Frame::NONE.fill(p.base).inner_margin(8))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            if page == 0 {
                                ui.label("Waiting for printer…");
                            } else {
                                ui.label(format!("Printing page {page}…"));
                            }
                            if page > 0 && ui.button("Cancel").clicked() {
                                job.cancel();
                            }
                        });
                    });
                return;
            }
        }
        if let Some(message) = self.notice {
            TopBottomPanel::bottom("notice")
                .frame(Frame::NONE.fill(p.base).inner_margin(8))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(message);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Dismiss").clicked() {
                                self.notice = None;
                            }
                        });
                    });
                });
        }
    }
    fn receive(&mut self, ctx: &Context) {
        while let Some(event) = self
            .profile
            .connection
            .as_ref()
            .and_then(|link| link.incoming.try_recv().ok())
        {
            match event {
                profile::Event::Launch(paths) => {
                    for path in paths {
                        self.add(path);
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                profile::Event::SaveError => self.notice = Some("Could not save reading history."),
            }
        }
        while let Ok(reply) = self.worker.rx.try_recv() {
            match reply {
                Reply::Files(paths) => {
                    self.choosing = false;
                    for path in paths {
                        self.add(path);
                    }
                }
                Reply::Text(id, page, text) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.view.text.receive(page, text);
                    }
                }
                Reply::Found(id, generation, results) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.view.text.find.receive(generation, results);
                    }
                }
                Reply::Copy(id, output) => {
                    if self.tabs.get(self.active).is_some_and(|t| t.id == id)
                        && let Some(text) = output
                        && !text.is_empty()
                    {
                        ctx.copy_text(text);
                    }
                }
                Reply::Outline(id, items) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.view.sidebar.outline = Some(items);
                    }
                }
                Reply::Preview(id, tile, image) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.view.sidebar.receive(ctx, tile, image);
                    }
                }
                Reply::Opened(id, result, wrong) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                        tab.state = match result {
                            Ok(doc) => {
                                tab.unlocked = wrong;
                                let pos = self.profile.opened(&tab.path);
                                tab.view.resume(pos, doc.sizes.len());
                                State::Ready(doc)
                            }
                            Err(OpenError::Locked) => State::Password {
                                input: String::new(),
                                wrong,
                                focus: true,
                            },
                            Err(OpenError::Failed(message)) => State::Error(message),
                        };
                    }
                }
                Reply::Rendered(key, image) => {
                    self.cache.pending.remove(&key);
                    if self.tabs.iter().any(|t| t.id == key.0) {
                        if let Some(image) = image {
                            self.cache.insert(ctx, key, image);
                        } else {
                            self.cache.failed.insert((key.0, key.1.page));
                        }
                    }
                }
            }
        }
        #[cfg(not(test))]
        for tab in &mut self.tabs {
            if matches!(&tab.state, State::Ready(doc) if doc.failed()) {
                tab.state = State::Error(crate::worker::FAILURE);
                tab.view = Reading::default();
                self.cache.close(tab.id);
            }
        }
    }
    fn shortcuts(&mut self, ctx: &Context) {
        #[cfg(windows)]
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)) {
            self.print(ctx);
        }
        let exit = self.fullscreen
            && !self
                .tabs
                .get(self.active)
                .is_some_and(|t| t.view.text.find.open);
        if ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::F11)
                || (exit && i.consume_key(Modifiers::NONE, Key::Escape))
        }) {
            self.fullscreen(ctx);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.choose();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W)) {
            self.close(self.active);
        }
        if self.tabs.is_empty() {
            return;
        }
        let len = self.tabs.len();
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab)) {
            self.active = (self.active + len - 1) % len;
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Tab)) {
            self.active = (self.active + 1) % len;
        }
        let tab = &mut self.tabs[self.active];
        if let State::Ready(doc) = &tab.state {
            let view = &mut tab.view;
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::COMMAND, Key::F) {
                    view.text.find.show();
                    return;
                }
                if i.consume_key(Modifiers::NONE, Key::F4) {
                    view.sidebar.toggle();
                }
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    if view.text.find.open {
                        view.text.find.close();
                    } else {
                        view.text.clear();
                    }
                    return;
                }
                if view.text.find.open {
                    if i.consume_key(Modifiers::SHIFT, Key::F3) {
                        view.text.find.navigate(true);
                    } else if i.consume_key(Modifiers::NONE, Key::F3) {
                        view.text.find.navigate(false);
                    }
                }
            });
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
                view.focus = true;
            }
            let editing = ctx.wants_keyboard_input();
            if !editing
                && ctx.input_mut(|i| {
                    i.events.iter().any(|e| matches!(e, Event::Copy))
                        || i.consume_key(Modifiers::COMMAND, Key::C)
                })
            {
                view.text.copy(ctx, tab.id, doc, &self.worker);
            }
            ctx.input_mut(|i| {
                // Read modifiers from each key event, even if Ctrl was released in this frame.
                if i.consume_key(Modifiers::COMMAND, Key::Plus)
                    || i.consume_key(Modifiers::COMMAND, Key::Equals)
                {
                    view.zoom(1.2);
                }
                if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                    view.zoom(1. / 1.2);
                }
                if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                    view.actual();
                }
                if i.consume_key(Modifiers::COMMAND, Key::R) {
                    view.rotate();
                }
                if editing {
                    return;
                }

                if i.key_pressed(Key::PageUp) {
                    view.jump(view.page.saturating_sub(1));
                }
                if i.key_pressed(Key::PageDown) {
                    view.jump((view.page + 1).min(doc.sizes.len() - 1));
                }
                if i.key_pressed(Key::Home) {
                    view.jump(0);
                }
                if i.key_pressed(Key::End) {
                    view.jump(doc.sizes.len() - 1);
                }
            });
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        self.profile.flush();
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.receive(ctx);
        for path in ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        }) {
            self.add(path);
        }
        self.shortcuts(ctx);
        ui::toolbar::show(ctx, self);
        let palette = ui::Palette::new(self.dark);
        self.status(ctx, palette);
        self.activate();
        #[cfg(all(windows, target_arch = "x86_64"))]
        if self.printing.is_none()
            && !self.choosing
            && let Some(updater) = &mut self.updater
        {
            updater.show(ctx, &self.tabs, self.active, palette);
        }
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if i != self.active {
                tab.view.text.release();
                tab.view.sidebar.release();
            } else if let State::Ready(doc) = &tab.state {
                ui::text::bar(ctx, palette, tab.id, doc, &mut tab.view, &self.worker);
                ui::sidebar::show(ctx, palette, tab.id, doc, &mut tab.view, &self.worker);
            }
        }
        let ready = matches!(
            self.tabs.get(self.active).map(|t| &t.state),
            Some(State::Ready(_))
        );
        CentralPanel::default()
            .frame(Frame::NONE.fill(if ready { palette.canvas } else { palette.base }))
            .show(ctx, |ui| {
                let Some(tab) = self.tabs.get_mut(self.active) else {
                    ui::start(ui, palette, self);
                    return;
                };
                let name = tab.name();
                let mut close = false;
                ui.push_id(tab.id, |ui| {
                    ui.set_min_size(ui.available_size());
                    match &mut tab.state {
                        State::Ready(doc) => ui::viewport::show(
                            ui,
                            tab.id,
                            doc,
                            &mut tab.view,
                            &mut self.cache,
                            &self.worker,
                        ),
                        State::Dormant | State::Loading => {
                            ui.centered_and_justified(|ui| {
                                ui.spinner();
                            });
                        }
                        State::Error(message) => {
                            close = ui::failure(ui, &name, message, palette);
                        }
                        State::Password {
                            input,
                            wrong,
                            focus,
                        } => {
                            let (unlock, cancel) =
                                ui::password(ui, &name, input, *wrong, focus, palette);
                            close = cancel;
                            if unlock {
                                self.worker
                                    .open(tab.id, tab.path.clone(), std::mem::take(input));
                                tab.state = State::Loading;
                            }
                        }
                    }
                });
                if close {
                    self.close(self.active);
                }
            });
        if let Some(tab) = self.tabs.get(self.active)
            && let Some(pos) = tab.view.position()
        {
            self.profile.update(&tab.path, pos);
        }
        self.profile.tick(ctx, self.dark);
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            ui::drop_hint(ctx, palette);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_tabs_are_lazy_and_reopen_at_their_reading_position() {
        use eframe::App as _;
        use std::time::{Duration, Instant};
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs.clear();
        let mut frame = eframe::Frame::_new_kittest();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../pdf-core/tests/fixtures/navigation.pdf");
        for n in 0..7 {
            app.add(path.with_file_name(format!("absent-{n}.pdf")));
        }
        app.add(path.clone());
        assert!(app.tabs.iter().all(|t| matches!(t.state, State::Dormant)));
        app.add(path.with_file_name("ninth.pdf"));
        assert_eq!(app.tabs.len(), 8);
        let mut draw = |app: &mut App| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820., 570.))),
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            );
        };
        let start = Instant::now();
        let wait = || {
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
        };
        while !matches!(app.tabs[7].state, State::Ready(_)) {
            draw(&mut app);
            wait();
        }
        assert!(
            app.tabs[..7]
                .iter()
                .all(|t| matches!(t.state, State::Dormant))
        );
        let original = app.tabs[7].id;
        let view = &mut app.tabs[7].view;
        view.rotate();
        view.zoom(2.);
        view.jump(1);
        view.text.find.query = "Alpha".into();
        view.text.find.show();
        while app.tabs[7].view.text.find.results.hits.len() != 3 {
            draw(&mut app);
            wait();
        }
        app.tabs[7].view.text.find.navigate(false);
        for _ in 0..3 {
            draw(&mut app);
        }
        app.tabs[7].view.jump(1);
        draw(&mut app);
        let saved = app.tabs[7].view.position().unwrap();
        app.active = 2;
        draw(&mut app);
        assert!(matches!(app.tabs[7].state, State::Dormant));
        assert_ne!(original, app.tabs[7].id);
        assert!(app.tabs[7].view.text.find.results.hits.is_empty());
        assert!(app.cache.pending.iter().all(|key| key.0 != original));
        app.profile.recent.clear();
        app.active = 7;
        while app.tabs[7].view.text.find.results.hits.len() != 3
            || !matches!(app.tabs[2].state, State::Error(_))
        {
            draw(&mut app);
            wait();
        }
        let view = &app.tabs[7].view;
        assert_eq!(view.text.find.current, 1);
        assert!(!view.text.find.reveal);
        let restored = view.position().unwrap();
        assert_eq!(restored.page, saved.page);
        assert_eq!(restored.turns, saved.turns);
        assert!(restored.zoom == saved.zoom);
        assert!((restored.anchor - saved.anchor).length() < 0.005);
    }

    fn chord(ctx: &Context, app: &mut App, key: Key) {
        let input = RawInput {
            // The whole chord, including the modifier release, arrived before repaint.
            modifiers: Modifiers::NONE,
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::CTRL | Modifiers::COMMAND,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.shortcuts(ctx));
    }

    #[test]
    fn drop_unlock_and_render_in_a_narrow_window() {
        use eframe::App as _;
        use std::time::{Duration, Instant};
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs.clear();
        let mut frame = eframe::Frame::_new_kittest();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../pdf-core/tests/fixtures/RC4-128.pdf");
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(660., 420.))),
            dropped_files: vec![DroppedFile {
                path: Some(path),
                ..Default::default()
            }],
            ..Default::default()
        };
        let start = Instant::now();
        let mut submitted = false;
        loop {
            let output = ctx.run(input.take(), |ctx| app.update(ctx, &mut frame));
            assert_eq!(app.tabs.len(), 1);
            if matches!(app.tabs[0].state, State::Password { .. }) && !submitted {
                input.events = vec![
                    Event::Text("reader".to_string()),
                    Event::Key {
                        key: Key::Enter,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    },
                ];
                submitted = true;
            }
            if submitted
                && output
                    .textures_delta
                    .set
                    .iter()
                    .any(|(id, _)| *id != TextureId::default())
            {
                assert!(matches!(app.tabs[0].state, State::Ready(_)));
                assert!(app.cache.failed.is_empty());
                assert!(ctx.used_rect().width() <= 660.);
                app.add(PathBuf::from("missing.pdf"));
                app.activate();
                assert!(matches!(app.tabs[0].state, State::Ready(_)));
                assert!(app.tabs[0].unlocked);
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "No rendered page arrived"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn find_navigate_drag_copy_and_toggle_pages() {
        use eframe::App as _;
        use std::time::Duration;
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs.clear();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../pdf-core/tests/fixtures/navigation.pdf");
        let doc = Arc::new(Document::open(&path, "").unwrap());
        let mut frame = eframe::Frame::_new_kittest();
        let mut view = Reading::default();
        view.text.receive(0, Box::new(doc.page_text(0)));
        app.tabs.push(Tab {
            id: 99,
            path,
            state: State::Ready(doc),
            view,
            unlocked: false,
        });
        app.active = 0;
        let mut tick = 0;
        let mut run = |app: &mut App, events: Vec<Event>| {
            tick += 1;
            let input = RawInput {
                time: Some(tick as f64 * 0.05),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(660., 620.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| app.update(ctx, &mut frame))
        };
        let key = |key, modifiers| Event::Key {
            key,
            modifiers,
            physical_key: None,
            pressed: true,
            repeat: false,
        };
        let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
        run(&mut app, vec![]);
        run(&mut app, vec![key(Key::F, ctrl)]);
        run(&mut app, vec![Event::Text("alpha".into())]);
        for _ in 0..100 {
            run(&mut app, vec![]);
            if app.tabs[0].view.text.find.results.hits.len() == 3 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.tabs[0].view.text.find.results.hits.len(), 3);
        run(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        assert_eq!(app.tabs[0].view.text.find.current, 1);
        run(&mut app, vec![key(Key::Enter, Modifiers::SHIFT)]);
        assert_eq!(app.tabs[0].view.text.find.current, 0);
        run(&mut app, vec![key(Key::F4, Modifiers::NONE)]);
        assert!(app.tabs[0].view.sidebar.open);
        assert!(ctx.used_rect().width() <= 660.);
        run(
            &mut app,
            vec![
                key(Key::Escape, Modifiers::NONE),
                key(Key::F4, Modifiers::NONE),
            ],
        );
        assert!(!app.tabs[0].view.text.find.open);
        app.tabs[0].view.jump(0);
        let mut image = None;
        for _ in 0..150 {
            let output = run(&mut app, vec![]);
            image = output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Mesh(m)
                    if m.texture_id != TextureId::default() && m.calc_bounds().height() > 400. =>
                {
                    Some(m.calc_bounds())
                }
                _ => None,
            });
            if image.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let rect = image.expect("expected a rendered page");
        let pointer = |x: f32, pressed| {
            let pos = rect.min + rect.size() * vec2(x / 600., 74. / 780.);
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        run(&mut app, pointer(51., true));
        run(&mut app, pointer(100., false));
        for event in [Event::Copy, key(Key::C, ctrl)] {
            let output = run(&mut app, vec![event]);
            assert!(
                output
                    .platform_output
                    .commands
                    .iter()
                    .any(|cmd| matches!(cmd,OutputCommand::CopyText(s) if s=="Alpha")),
                "{:?}",
                output.platform_output.commands
            );
        }
    }

    #[test]
    fn close_reopen_restores_reading_point_and_deduplicates_launch() {
        use crate::ui::viewport::{Fit, Position, Zoom};
        use eframe::App as _;
        let ctx = Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = App::new(&ctx);
        app.tabs.clear();
        app.active = 0;
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../pdf-core/tests/fixtures/navigation.pdf");
        let path = std::path::absolute(file).unwrap();
        let target = Position {
            page: 1,
            anchor: vec2(0.62, 0.28),
            turns: 1,
            zoom: Zoom {
                fit: Fit::Manual,
                scale: 2.,
            },
        };
        app.profile.opened(&path);
        app.profile.update(&path, target);
        for [width, height] in [[820., 570.], [660., 420.]] {
            app.add(path.clone());
            app.add(path.clone());
            assert_eq!(app.tabs.len(), 1);
            for _ in 0..200 {
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |c| app.update(c, &mut frame));
                if app.tabs[0].view.position().is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let pos = app.tabs[0].view.position().unwrap();
            assert_eq!(pos.page, target.page);
            assert_eq!(pos.turns, target.turns);
            assert!(pos.zoom == target.zoom);
            assert!(
                (pos.anchor - target.anchor).length() < 0.002,
                "{:?}",
                pos.anchor
            );
            app.close(0);
        }
        for n in 0..11 {
            app.profile.opened(
                &path.with_file_name(format!("very-long-file-name-{n}-{}.pdf", "x".repeat(80))),
            );
        }
        for key in [Key::F11, Key::Escape] {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(660., 420.))),
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            };
            let _ = ctx.run(raw, |c| app.update(c, &mut frame));
            assert_eq!(app.fullscreen, key == Key::F11);
            assert!(ctx.used_rect().width() <= 660.);
        }
    }

    #[test]
    fn quick_chords_preserve_per_tab_state() {
        let ctx = Context::default();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../pdf-core/tests/fixtures/AES-128.pdf");
        let doc = Arc::new(Document::open(&path, "reader").unwrap());
        let mut app = App {
            tabs: (1..=2)
                .map(|id| Tab {
                    id,
                    path: path.clone(),
                    state: State::Ready(doc.clone()),
                    view: Reading::default(),
                    unlocked: true,
                })
                .collect(),
            active: 0,
            next_id: 2,
            worker: Worker::new(&ctx),
            cache: Cache::new(),
            choosing: false,
            dark: false,
            profile: Default::default(),
            notice: None,
            fullscreen: false,
            #[cfg(windows)]
            printing: None,
            #[cfg(all(windows, target_arch = "x86_64"))]
            updater: None,
        };
        app.reorder(0, 1);
        assert_eq!(app.active, 1);
        assert_eq!(app.tabs[app.active].id, 1);
        app.reorder(1, 0);
        chord(&ctx, &mut app, Key::R);
        chord(&ctx, &mut app, Key::Equals);
        assert_eq!(app.tabs[0].view.turns, 1);
        assert_eq!(app.tabs[0].view.scale, 1.2);
        chord(&ctx, &mut app, Key::Tab);
        assert_eq!(app.active, 1);
        assert_eq!(app.tabs[1].view.turns, 0);
        chord(&ctx, &mut app, Key::W);
        assert_eq!(app.active, 0);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].view.turns, 1);
        chord(&ctx, &mut app, Key::Num0);
        assert_eq!(app.tabs[0].view.scale, 1.);
    }
}
