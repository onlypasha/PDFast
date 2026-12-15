//! Render the same input trace without a window or a display refresh limit.
//! "work" measures CPU, upload and GPU completion. "frame" includes pacing.
#![forbid(unsafe_code)]
#[allow(dead_code)] // Benchmarks do not launch the desktop updater.
mod app;
mod benchmark;
mod cache;
#[allow(dead_code)] // Always supplied a temporary profile by the driver.
mod instance;
mod native;
mod ui;
mod worker;

use eframe::{
    App as _,
    egui::*,
    egui_wgpu::{Renderer, ScreenDescriptor, WgpuSetup},
};
use std::time::{Duration, Instant};

fn main() {
    #[cfg(not(test))]
    if worker::enter_worker() {
        return;
    }

    let WgpuSetup::CreateNew(setup) = native::options().wgpu_options.wgpu_setup else {
        unreachable!()
    };
    let gpu = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter = pollster::block_on(gpu.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: setup.power_preference,
        ..Default::default()
    }))
    .unwrap();
    let info = adapter.get_info();
    println!("gpu,{:?},{}", info.backend, info.name);
    println!("output,offscreen");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&(setup.device_descriptor)(&adapter))).unwrap();
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let mut renderer = Renderer::new(&device, format, Default::default());
    let screen = ScreenDescriptor {
        size_in_pixels: [1325, 975],
        pixels_per_point: 1.25,
    };
    let target = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("frame budget"),
            size: wgpu::Extent3d {
                width: 1325,
                height: 975,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let ctx = Context::default();
    let mut frame = eframe::Frame::_new_kittest();
    let mut app = app::App::new(&ctx);
    app.cache.enable_gpu(&device, &queue, format);
    assert!(!app.tabs.is_empty(), "Pass a PDF to tools/benchmark.py");
    let profile =
        std::env::var_os("PDFAST_BENCH_DESKTOP").expect("Pass --desktop for a temporary profile");
    let (settings, desktop) = instance::Instance::acquire(profile.into(), &[])
        .unwrap()
        .unwrap()
        .attach(&ctx)
        .unwrap();
    app.profile = settings;
    println!("desktop,true");
    let mut run =
        benchmark::Benchmark::new(app, &eframe::CreationContext::_new_kittest(ctx.clone()));
    let start = Instant::now();
    let interval = Duration::from_secs_f64(1. / 60.);
    let mut deadline = start;
    let mut samples = Vec::new();
    loop {
        assert!(
            start.elapsed() < Duration::from_secs(70),
            "Timed out waiting for PDF"
        );
        let mut input = RawInput {
            time: Some(start.elapsed().as_secs_f64()),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1060., 780.))),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(1.25);
        run.raw_input_hook(&ctx, &mut input);
        let Some(phase) = run.current_phase() else {
            break;
        };
        let begin = Instant::now();
        let output = ctx.run(input, |ctx| run.update(ctx, &mut frame));
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        let mut encoder = device.create_command_encoder(&Default::default());
        for (id, delta) in &output.textures_delta.set {
            renderer.update_texture(&device, &queue, *id, delta);
        }
        let extra = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        queue.submit(extra.into_iter().chain([encoder.finish()]));
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        for id in &output.textures_delta.free {
            renderer.free_texture(id);
        }
        samples.push((phase, begin.elapsed()));
        deadline += interval;
        let now = Instant::now();
        if deadline > now {
            std::thread::sleep(deadline - now);
        } else {
            deadline = now;
        }
    }
    // The last motion interval has ended. Stop attributing log flushing
    // and worker teardown to scrolling, including when stdout is buffered.
    println!("phase,shutdown");
    for (phase, work) in samples {
        println!("work,{phase},{:.4}", work.as_secs_f64() * 1000.);
    }
    run.app.on_exit();
    drop(run);
    desktop.join().unwrap();
    println!("done");
}
