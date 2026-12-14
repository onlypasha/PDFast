//! Exercise repeated open, close, navigation, tab switching and error recovery.
//! tools/daily_use.py supplies local test files, never personal documents.
#![forbid(unsafe_code)]
#[allow(dead_code)] // The desktop entry point owns persistence and launch forwarding.
mod app;
mod cache;
mod native;
mod ui;
mod worker;

use app::{App, State};
use eframe::egui;
use std::{path::PathBuf, time::Instant};

fn main() -> eframe::Result {
    #[cfg(not(test))]
    if worker::enter_worker() {
        return Ok(());
    }

    eframe::run_native(
        "PDFast",
        native::options(),
        Box::new(|cc| {
            let info = cc.wgpu_render_state.as_ref().unwrap().adapter.get_info();
            println!("gpu,{:?},{}", info.backend, info.name);
            let app = App::new(&cc.egui_ctx);
            assert_eq!(app.tabs.len(), 1, "provide one initial document");
            let path = app.tabs[0].path.clone();
            Ok(Box::new(Session {
                app,
                path,
                step: 0,
                stable: 0,
                first: false,
                started: Instant::now(),
            }))
        }),
    )
}

struct Session {
    app: App,
    path: PathBuf,
    step: usize,
    stable: usize,
    first: bool,
    started: Instant,
}

impl Session {
    fn advance(&mut self, ctx: &egui::Context) {
        let step = self.step;
        let stage = match step {
            0..=19 if step.is_multiple_of(2) => "open",
            0..=19 => "close",
            20 => "five_tabs",
            21..=25 => "switch",
            26 => "last_page",
            27 => "rotate",
            28 => "bad_file",
            29 => "recover",
            30 => "close_all",
            _ => unreachable!(),
        };
        if !self.first {
            self.first = true;
            self.started = Instant::now();
            println!("phase,{stage},{step}");
            match step {
                0 | 20 | 28 => {}
                1..=19 if !step.is_multiple_of(2) => self.app.close(0),
                2..=18 => {}
                21..=25 => self.app.active = step - 21,
                26 => self.app.tabs[4].view.jump(99),
                27 => self.app.tabs[4].view.rotate(),
                29 => self.app.close(5),
                30 => {
                    while !self.app.tabs.is_empty() {
                        self.app.close(0);
                    }
                }
                _ => unreachable!(),
            }
        }
        assert!(
            self.started.elapsed().as_secs() < 15,
            "timed out at {stage} {step}"
        );
        let expected = match step {
            0..=19 => usize::from(step.is_multiple_of(2)),
            28 => 6,
            30 => 0,
            _ => 5,
        };
        let ready = self.app.tabs.len() == expected
            && self.app.cache.pending.is_empty()
            && self.app.tabs.iter().enumerate().all(|(i, t)| {
                if i == 5 {
                    return matches!(t.state, State::Error(_));
                }
                if i != self.app.active {
                    return matches!(t.state, State::Dormant);
                }
                matches!(t.state, State::Ready(_))
                    && !t.view.missing_pixels
                    && !t.view.using_preview
            });
        self.stable = if ready { self.stable + 1 } else { 0 };
        if self.stable == 12 {
            if matches!(step, 26 | 27 | 29) {
                let view = &self.app.tabs[self.app.active].view;
                assert_eq!(view.page, 99);
                assert_eq!(view.turns, u8::from(step != 26));
            }
            let manager = ctx.tex_manager();
            let tiles = manager
                .read()
                .allocated()
                .filter(|(_, m)| m.name == "PDF tile")
                .count();
            if expected == 0 {
                assert_eq!(tiles, 0);
            } else if step != 28 {
                assert!(tiles > 0);
            }
            println!("settled,{stage},{step},{expected},{tiles}");
            self.step += 1;
            self.first = false;
            self.stable = 0;
        }
    }
}
impl eframe::App for Session {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if self.first {
            return;
        }
        let mut drop_file = |path| {
            input.dropped_files.push(egui::DroppedFile {
                path: Some(path),
                ..Default::default()
            })
        };
        match self.step {
            2..=18 if self.step.is_multiple_of(2) => drop_file(self.path.clone()),
            20 => {
                for i in 0..5 {
                    drop_file(self.path.with_file_name(format!("tab-{i}.pdf")));
                }
            }
            28 => drop_file(self.path.with_file_name("invalid.pdf")),
            _ => {}
        }
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.step > 30 {
            println!("done");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Let the app receive dropped files before evaluating the stage.
        // Switches and jumps take effect on the following frame.
        self.app.update(ctx, frame);
        if ctx.current_pass_index() == 0 {
            self.advance(ctx);
        }
        ctx.request_repaint();
    }
}
