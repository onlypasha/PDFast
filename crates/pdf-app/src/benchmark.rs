//! Opt-in benchmark. Drive the same native eframe loop, input handling, workers
//! and GPU presentation as the regular viewer. Time each native frame only once.
use crate::app::{App, State};
use eframe::{Frame, egui::*};
use std::time::Instant;

const PHASES: [&str; 7] = [
    "warmup",
    "idle",
    "scroll",
    "pause",
    "zoom",
    "settle",
    "tiled_scroll",
];
const COUNTS: [usize; 7] = [60, 90, 300, 45, 300, 60, 300];

pub struct Benchmark {
    pub(crate) app: App,
    phase: usize,
    tick: usize,
    last: Option<Instant>,
    next_input: Option<Instant>,
    timings: Vec<f64>,
    started: Instant,
    min_zoom: f32,
    max_zoom: f32,
    pages: (usize, usize),
    ready: bool,
    missing: usize,
    previews: usize,
    switches: usize,
    settled: usize,
    switched_at: Instant,
}

impl Benchmark {
    pub(crate) fn current_phase(&self) -> Option<&'static str> {
        PHASES.get(self.phase).copied()
    }

    pub fn new(mut app: App, cc: &eframe::CreationContext<'_>) -> Self {
        if let Ok(query) = std::env::var("PDFAST_BENCH_FIND")
            && let Some(tab) = app.tabs.get_mut(app.active)
        {
            tab.view.text.find.query = query;
            tab.view.text.find.show();
            tab.view.sidebar.toggle();
        }
        if let Some(gpu) = &cc.wgpu_render_state {
            let info = gpu.adapter.get_info();
            println!("gpu,{:?},{}", info.backend, info.name);
        }
        let switches = std::env::var("PDFAST_BENCH_SWITCHES")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        if switches > 0 {
            assert!(app.tabs.len() >= 2);
            println!("phase,switch");
        }
        let paced =
            cc.wgpu_render_state.is_some() && std::env::var_os("PDFAST_BENCH_PACED").is_some();
        if paced {
            println!("input_hz,60");
        }
        Self {
            app,
            phase: 0,
            tick: 0,
            last: None,
            next_input: paced.then(Instant::now),
            timings: Vec::with_capacity(300),
            started: Instant::now(),
            min_zoom: f32::MAX,
            max_zoom: 0.,
            pages: (usize::MAX, 0),
            ready: false,
            missing: 0,
            previews: 0,
            switches,
            settled: 0,
            switched_at: Instant::now(),
        }
    }

    fn finish_phase(&mut self) {
        let name = PHASES[self.phase];
        if let Some(tab) = self.app.tabs.get(self.app.active)
            && tab.view.text.find.open
        {
            println!(
                "find,{name},{},{}",
                tab.view.text.find.results.hits.len(),
                tab.view.sidebar.open
            );
        }
        let (first, last) = self.pages;
        println!("coverage,{name},{},{}", self.missing, self.previews);
        self.missing = 0;
        self.previews = 0;
        println!(
            "result,{name},{first},{last},{:.4},{:.4}",
            self.min_zoom, self.max_zoom
        );
        for ms in self.timings.drain(..) {
            println!("frame,{name},{ms:.4}");
        }
        self.phase += 1;
        self.tick = 0;
        self.min_zoom = f32::MAX;
        self.max_zoom = 0.;
        self.pages = (usize::MAX, 0);
    }
}

impl eframe::App for Benchmark {
    fn on_exit(&mut self) {
        self.app.on_exit();
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        // Some Windows sessions run uncapped when presentation isn't visible.
        // Limit only synthetic input. Keep actual elapsed intervals, including
        // stalls, and never issue a burst of events to catch up.
        if let Some(next) = &mut self.next_input {
            let interval = std::time::Duration::from_secs_f64(1. / 60.);
            let now = Instant::now();
            if *next > now {
                std::thread::sleep(*next - now);
            } else if now - *next > interval {
                *next = now;
            }
            *next += interval;
        }
        if !self.ready || self.phase >= PHASES.len() {
            return;
        }
        let now = Instant::now();
        if let Some(prev) = self.last.replace(now) {
            self.timings.push((now - prev).as_secs_f64() * 1000.);
            if self.tick == COUNTS[self.phase] {
                self.finish_phase();
                if self.phase == PHASES.len() || (self.app.tabs.is_empty() && self.phase == 2) {
                    self.phase = PHASES.len();
                    return;
                }
            }
        }
        let name = PHASES[self.phase];
        if self.tick == 0 {
            #[cfg(windows)]
            if name == "pause" && std::env::var_os("PDFAST_BENCH_PRINT").is_some() {
                self.app.measure_print();
            }
            let viewport = ctx.content_rect();
            println!(
                "phase,{name},{:.3},{:.0},{:.0},{}",
                self.started.elapsed().as_secs_f64(),
                viewport.width(),
                viewport.height(),
                ctx.pixels_per_point()
            );
            self.last = Some(Instant::now());
        }
        let (dy, modifiers) = match name {
            "scroll" | "tiled_scroll" => {
                (if self.tick < 150 { -18. } else { 18. }, Modifiers::NONE)
            }
            // 3 ramps of 100 frames: in, out, in. ~2.7x the initial scale.
            "zoom" => (
                if (100..200).contains(&self.tick) {
                    -2.
                } else {
                    2.
                },
                Modifiers::COMMAND,
            ),
            _ => (0., Modifiers::NONE),
        };
        input
            .events
            .push(Event::PointerMoved(ctx.content_rect().center()));
        if dy != 0. {
            input.modifiers = modifiers;
            input.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., dy),
                modifiers,
            });
        }
        self.tick += 1;
    }
    fn update(&mut self, ctx: &Context, frame: &mut Frame) {
        if self.current_phase().is_none() {
            println!("done");
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.app.update(ctx, frame);
        ctx.request_repaint();
        let Some(tab) = self.app.tabs.get(self.app.active) else {
            self.ready = true;
            self.pages = (0, 0);
            self.min_zoom = 0.;
            return;
        };
        match tab.state {
            State::Ready(_) => {
                let view = &tab.view;
                if self.switches > 0 {
                    assert!(self.switched_at.elapsed().as_secs() < 30);
                    if ctx.current_pass_index() == 0
                        && !view.missing_pixels
                        && !view.using_preview
                        && self.app.cache.pending.is_empty()
                    {
                        self.settled += 1;
                        if self.settled == 4 {
                            println!(
                                "switch,{},{},{:.3}",
                                self.switches,
                                self.app.active,
                                self.switched_at.elapsed().as_secs_f64() * 1000.
                            );
                            self.settled = 0;
                            self.switches -= 1;
                            self.app.active = (self.app.active + 1) % self.app.tabs.len();
                            self.switched_at = Instant::now();
                        }
                    } else if ctx.current_pass_index() == 0 {
                        self.settled = 0;
                    }
                    return;
                }
                if self.ready && ctx.current_pass_index() == 0 {
                    self.missing += usize::from(view.missing_pixels);
                    self.previews += usize::from(view.using_preview);
                }
                self.min_zoom = self.min_zoom.min(view.scale);
                self.max_zoom = self.max_zoom.max(view.scale);
                self.pages.0 = self.pages.0.min(view.page + 1);
                self.pages.1 = self.pages.1.max(view.page + 1);
                self.ready = true;
            }
            State::Loading | State::Dormant
                if self.ready || self.switched_at.elapsed().as_secs() < 30 => {}
            _ => {
                println!("error,cannot open document");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
