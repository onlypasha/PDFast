//! Isolated DX12 comparison using the viewer's regular benchmark loop.
#![forbid(unsafe_code)]
#[allow(dead_code)] // The desktop entry point owns persistence and launch forwarding.
mod app;
mod benchmark;
mod cache;
mod native;
mod ui;
mod worker;
use eframe::{egui, egui_wgpu};
use std::sync::Arc;

fn main() -> eframe::Result {
    #[cfg(not(test))]
    if worker::enter_worker() {
        return Ok(());
    }

    let variant = std::env::var("PDFAST_DX12_TEST").expect("use tools/evaluate_dx12.py");
    let mut options = native::options();
    let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup else {
        unreachable!()
    };
    let descriptor = setup.device_descriptor.clone();
    let limit = match variant.as_str() {
        "baseline" | "reuse" => 8192,
        "small" => 2048,
        _ => panic!("unknown DX12 experiment"),
    };
    setup.device_descriptor = Arc::new(move |adapter| {
        let mut device = descriptor(adapter);
        device.required_limits.max_non_sampler_bindings = limit;
        device
    });
    eframe::run_native(
        "PDFast",
        options,
        Box::new(move |cc| {
            let gpu = cc.wgpu_render_state.as_ref().unwrap();
            assert_eq!(gpu.adapter.get_info().backend, wgpu::Backend::Dx12);
            assert_eq!(gpu.device.limits().max_non_sampler_bindings, limit);
            let mut app = app::App::new(&cc.egui_ctx);
            app.cache.experiment.reuse = variant == "reuse";
            println!("variant,{variant},{limit}");
            Ok(Box::new(Evaluation {
                run: benchmark::Benchmark::new(app, cc),
                device: gpu.device.clone(),
                closed: 0,
                peak: [0; 2],
            }))
        }),
    )
}

struct Evaluation {
    run: benchmark::Benchmark,
    device: wgpu::Device,
    closed: usize,
    peak: [isize; 2],
}

impl Evaluation {
    fn sample(&mut self, report: Option<&str>) {
        let counters = self.device.get_internal_counters().hal;
        let texture = counters.texture_memory.read();
        let buffer = counters.buffer_memory.read();
        self.peak[0] = self.peak[0].max(texture);
        self.peak[1] = self.peak[1].max(buffer);
        if let Some(stage) = report {
            let uploads = &self.run.app.cache.experiment;
            println!(
                "resources,{stage},{},{texture},{buffer},{},{},{},{}",
                counters.textures.read(),
                self.peak[0],
                self.peak[1],
                uploads.created,
                uploads.rewritten
            );
            self.peak = [0; 2];
        }
    }
}

impl eframe::App for Evaluation {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let before = self.run.current_phase();
        if before.is_some() {
            self.run.raw_input_hook(ctx, input);
            if before != self.run.current_phase() {
                self.sample(before);
                if self.run.current_phase().is_none() {
                    self.run.app.close(0);
                    println!("phase,closed");
                }
            } else {
                self.sample(None);
            }
        } else {
            self.closed += 1;
            if self.closed == 180 {
                self.sample(Some("closed"));
            } else {
                self.sample(None);
            }
        }
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.run.current_phase().is_none() && self.closed < 180 {
            self.run.app.update(ctx, frame);
            ctx.request_repaint();
        } else {
            self.run.update(ctx, frame);
        }
    }
}
