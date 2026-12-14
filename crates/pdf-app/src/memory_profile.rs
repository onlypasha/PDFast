//! Development-only component probes. See tools/profile_memory.py for the
//! Windows sampling protocol. Each mode runs in a fresh process.
#![forbid(unsafe_code)]

#[allow(dead_code)] // The desktop entry point owns persistence and launch forwarding.
mod app;
mod cache;
mod native;
mod ui;
mod worker;

use eframe::{
    egui::{self, ColorImage, Context},
    egui_wgpu,
};
use pdf_core::{Document, Filter, Tile};
use peak_alloc::PeakAlloc;
use std::{
    hint::black_box,
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
};

#[global_allocator]
static HEAP: PeakAlloc = PeakAlloc;

// Pause at a boundary until the parent has sampled the native process.
// Snapshot the heap before creating the transient wgpu allocation report.
fn mark(label: &str, ctx: Option<&Context>, device: Option<&wgpu::Device>) {
    let live = HEAP.current_usage();
    let peak = HEAP.peak_usage();
    let mut pdf = 0;
    let mut other = 0;
    let mut count = 0;
    if let Some(ctx) = ctx {
        for (_, t) in ctx.tex_manager().read().allocated() {
            if t.name == "PDF tile" {
                pdf += t.bytes_used();
                count += 1;
            } else {
                other += t.bytes_used();
            }
        }
    }
    let (allocated, reserved) = device
        .and_then(wgpu::Device::generate_allocator_report)
        .map(|r| (r.total_allocated_bytes, r.total_reserved_bytes))
        .unwrap_or_default();
    println!("{label},{live},{peak},{count},{pdf},{other},{allocated},{reserved}");
    io::stdout().flush().unwrap();
    let mut line = String::new();
    assert!(
        io::stdin().read_line(&mut line).unwrap() > 0,
        "use tools/profile_memory.py"
    );
    drop(line);
    HEAP.reset_peak_usage();
}

fn point(label: &str) {
    mark(label, None, None);
}

fn path() -> PathBuf {
    std::env::var_os("PDFAST_PROFILE_FILE")
        .expect("missing PDF")
        .into()
}

fn main() -> eframe::Result {
    #[cfg(not(test))]
    if worker::enter_worker() {
        return Ok(());
    }

    // Initialize both stdio streams before recording the first baseline.
    let _ = io::stdin();
    let _ = io::stdout();
    let mode = std::env::var("PDFAST_PROFILE_MODE").expect("use tools/profile_memory.py");
    point("init");
    point("baseline");
    match mode.as_str() {
        "gpu" | "storage" => graphics(mode == "storage"),
        "egui" => interface(),
        "pool" => workers(),
        "cache" => textures(),
        "dialog" => dialog(),
        "document" => document(false),
        "tile" => document(true),
        "stages" => renderer(),
        "native" => return native_viewer(false),
        "surface" => return native_viewer(true),
        _ => panic!("unrecognized probe"),
    }
    Ok(())
}

fn dialog() {
    let ctx = Context::default();
    let worker = worker::Worker::new(&ctx);
    std::thread::sleep(std::time::Duration::from_millis(100));
    point("worker_ready");
    worker.pick();
    std::thread::sleep(std::time::Duration::from_millis(1800));
    assert!(worker.rx.is_empty(), "Dialog was closed before measurement");
    point("dialog_open");
    let reply = worker.rx.recv().unwrap();
    assert!(
        matches!(reply,worker::Reply::Files(ref paths) if paths.is_empty()),
        "Cancel the dialog without selecting files"
    );
    point("dialog_closed");
}

// Separate LRU metadata from staging pixels, without creating a device.
fn textures() {
    let ctx = Context::default();
    let mut cache = cache::Cache::new();
    cache.set_working_set(12 * 1024 * 1024);
    let manager = ctx.tex_manager();
    drop(manager.write().take_delta());
    mark("cache_empty", Some(&ctx), None);
    for i in 0..12 {
        let mut tile = geometry(true);
        tile.origin = [i % 3 * 512, i / 3 * 512];
        let image = ColorImage::filled([512; 2], egui::Color32::WHITE);
        cache.insert(&ctx, (1, tile), image);
        if i % 2 == 1 {
            if i == 1 {
                mark("staging_pair", Some(&ctx), None);
            }
            drop(manager.write().take_delta());
        }
    }
    mark("cache_metadata", Some(&ctx), None);
    cache.close(1);
    drop(manager.write().take_delta());
    mark("evicted", Some(&ctx), None);
}

fn graphics(storage_only: bool) {
    let options = native::options();
    let setup = &options.wgpu_options.wgpu_setup;
    let egui_wgpu::WgpuSetup::CreateNew(config) = setup else {
        unreachable!()
    };
    point("options");
    let instance = pollster::block_on(setup.new_instance());
    point("instance");
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: config.power_preference,
        ..Default::default()
    }))
    .unwrap();
    point("adapter");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&(config.device_descriptor)(&adapter))).unwrap();
    mark("device", None, Some(&device));
    let mut pipeline = egui_wgpu::Renderer::new(
        &device,
        wgpu::TextureFormat::Bgra8Unorm,
        egui_wgpu::RendererOptions {
            msaa_samples: options.multisampling as _,
            dithering: options.dithering,
            ..Default::default()
        },
    );
    mark("pipeline", None, Some(&device));
    // Transfer the same 12 tiles as the CPU-only cache probe. Reuse a
    // single source so the staging pixels are not mistaken for GPU storage.
    let image = egui::epaint::ImageDelta::full(
        ColorImage::filled([512; 2], egui::Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    let sync = || {
        queue.submit([]);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    };
    mark("source", None, Some(&device));
    if storage_only {
        // Mirror egui-wgpu's texture descriptor and copy layout. Isolate
        // allocation from the first transfer and subsequent overwrites.
        let size = wgpu::Extent3d {
            width: 512,
            height: 512,
            depth_or_array_layers: 1,
        };
        let tiles = std::array::from_fn::<_, 12, _>(|_| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[wgpu::TextureFormat::Rgba8Unorm],
            })
        });
        mark("allocated", None, Some(&device));
        let egui::ImageData::Color(pixels) = &image.image;
        for stage in ["written", "overwritten"] {
            for pair in tiles.chunks(2) {
                for tile in pair {
                    queue.write_texture(
                        tile.as_image_copy(),
                        bytemuck::cast_slice(&pixels.pixels),
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(2048),
                            rows_per_image: Some(512),
                        },
                        size,
                    );
                }
                sync();
            }
            mark(stage, None, Some(&device));
        }
        drop(tiles);
        sync();
        mark("free_textures", None, Some(&device));
    } else {
        for (cycle, stage) in ["twelve_textures", "second_batch", "third_batch"]
            .into_iter()
            .enumerate()
        {
            let start = cycle as u64 * 12 + 1;
            for id in start..start + 12 {
                pipeline.update_texture(&device, &queue, egui::TextureId::Managed(id), &image);
                if id % 2 == 0 {
                    sync();
                }
                if id == 2 {
                    mark("two_textures", None, Some(&device));
                }
            }
            mark(stage, None, Some(&device));
            for id in start..start + 12 {
                pipeline.free_texture(&egui::TextureId::Managed(id));
            }
            sync();
            mark(
                ["free_textures", "free_second", "free_third"][cycle],
                None,
                Some(&device),
            );
        }
    }
    drop(image);
    drop(pipeline);
    drop(queue);
    drop(device);
    drop(adapter);
    drop(instance);
    point("released");
}

fn interface() {
    let ctx = Context::default();
    mark("context", Some(&ctx), None);
    ui::setup(&ctx);
    mark("fonts_style", Some(&ctx), None);
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1060., 780.),
        )),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(1.25);
    for i in 0..3 {
        let output = ctx.run(input.take(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui::welcome(ui, ui::Palette::new(true));
            });
        });
        let shapes = ctx.tessellate(output.shapes, output.pixels_per_point);
        black_box(&shapes);
        if i == 0 {
            mark("first_frame", Some(&ctx), None);
        }
    }
    mark("ui_ready", Some(&ctx), None);
    drop(ctx);
    point("released");
}

fn workers() {
    let (tx, rx) = crossbeam_channel::unbounded::<worker::Reply>();
    tx.send(worker::Reply::Files(vec![])).unwrap();
    drop(rx.recv().unwrap());
    point("channel");
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .stack_size(8 * 1024 * 1024)
        .build()
        .unwrap();
    pool.broadcast(|_| ());
    point("pool");
    drop(pool);
    drop((tx, rx));
    std::thread::sleep(std::time::Duration::from_millis(80));
    point("released");
}

fn input_bytes() -> Vec<u8> {
    let data = std::fs::read(path()).unwrap();
    point("file");
    data
}

fn geometry(tiled: bool) -> Tile {
    // The 600x780 sample at fit-page (84.1%) and 228.6%, 125% DPI.
    let full = if tiled { [1715, 2229] } else { [631, 820] };
    Tile {
        page: 0,
        turns: 0,
        filter: Filter::Original,
        full,
        origin: [0; 2],
        size: if tiled { [512; 2] } else { full },
    }
}

fn document(tiled: bool) {
    let doc = Document::parse(input_bytes(), "").unwrap();
    point("parse");
    let tile = geometry(tiled);
    let mut image = ColorImage::filled(tile.size.map(|v| v as usize), egui::Color32::TRANSPARENT);
    point("pixels");
    doc.render_into(tile, bytemuck::cast_slice_mut(&mut image.pixels))
        .unwrap();
    black_box(&image);
    point("render");
    drop(image);
    point("drop_pixels");
    drop(doc);
    point("released");
}

// Decompose the same first-page render into CPU phases. Validate that its
// output is identical to the real pdf-core path before accepting results.
fn renderer() {
    use hayro::{
        hayro_interpret::util::TransformExt,
        kurbo::Affine,
        vello_cpu::{
            PixmapMut, RasterizerSettings, RenderContext, TargetInit, color::palette::css::WHITE,
        },
    };
    let pdf = hayro::hayro_syntax::Pdf::new(input_bytes()).unwrap();
    let page = &pdf.pages()[0];
    let (w, h) = page.render_dimensions();
    point("syntax");
    let tile = geometry(false);
    let [width, height] = tile.full;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let target = PixmapMut::new(width as u16, height as u16, &mut pixels).unwrap();
    point("pixels");
    let mut ctx = RenderContext::new(width as u16, height as u16);
    point("vello_context");
    let transform = Affine::scale_non_uniform(width as f64 / w as f64, height as f64 / h as f64)
        * page.initial_transform(true).to_kurbo();
    hayro::render_into(
        page,
        &hayro::RenderCache::new(),
        &Default::default(),
        &Default::default(),
        &mut ctx,
        transform,
    );
    ctx.flush();
    point("interpret_scene");
    ctx.render_with(
        target,
        &mut Default::default(),
        RasterizerSettings {
            target_init: TargetInit::Clear(WHITE),
            ..Default::default()
        },
    );
    point("rasterize");
    drop(ctx);
    point("drop_scene");
    let expected = Document::open(&path(), "").unwrap().render(tile).unwrap();
    assert!(
        pixels == expected,
        "CPU probe diverged from production renderer"
    );
}

fn native_viewer(surface_only: bool) -> eframe::Result {
    let mut options = native::options();
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        let descriptor = setup.device_descriptor.clone();
        setup.device_descriptor = Arc::new(move |adapter| {
            point("before_device");
            descriptor(adapter)
        });
    }
    point("options");
    eframe::run_native(
        "PDFast",
        options,
        Box::new(move |cc| {
            let device = cc.wgpu_render_state.as_ref().unwrap().device.clone();
            mark("eframe_ready", Some(&cc.egui_ctx), Some(&device));
            let app = (!surface_only).then(|| app::App::new(&cc.egui_ctx));
            if app.is_some() {
                mark("app_init", Some(&cc.egui_ctx), Some(&device));
            }
            Ok(Box::new(Viewer {
                app,
                device,
                tick: 0,
            }))
        }),
    )
}

struct Viewer {
    app: Option<app::App>,
    device: wgpu::Device,
    tick: usize,
}

impl eframe::App for Viewer {
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        if self.app.is_none() {
            return;
        }
        if self.tick == 50 {
            input.dropped_files.push(egui::DroppedFile {
                path: Some(path()),
                ..Default::default()
            });
        }
        if (100..250).contains(&self.tick) || (405..555).contains(&self.tick) {
            input
                .events
                .push(egui::Event::PointerMoved(ctx.content_rect().center()));
            input.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -18.),
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        if ctx.current_pass_index() == 0 {
            let snapshot = |name| mark(name, Some(ctx), Some(&self.device));
            if self.app.is_none() && self.tick >= 49 {
                if self.tick == 49 {
                    snapshot("surface_ready");
                    self.tick += 1;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            match self.tick {
                49 => snapshot("empty"),
                99 => snapshot("fit"),
                284 => {
                    snapshot("scrolled");
                    let view = &mut self.app.as_mut().unwrap().tabs[0].view;
                    view.jump(0);
                    view.zoom(std::f32::consts::E);
                }
                404 => snapshot("tiled"),
                594 => {
                    snapshot("tiled_scrolled");
                }
                595 => self.app.as_mut().unwrap().close(0),
                630 => {
                    snapshot("closed");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            if matches!(self.tick, 99 | 284 | 404 | 594) {
                let tab = &self.app.as_ref().unwrap().tabs[0];
                assert!(
                    matches!(tab.state, app::State::Ready(_))
                        && !tab.view.missing_pixels
                        && !tab.view.using_preview
                );
            }
            self.tick += 1;
        }
        if let Some(app) = &mut self.app {
            app.update(ctx, frame);
        }
        ctx.request_repaint();
    }
}
