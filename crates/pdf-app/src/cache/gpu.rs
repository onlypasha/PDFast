use eframe::{
    egui::{self, Rect},
    egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor},
};
use pdf_core::pixels::Encoding;
use std::sync::Arc;

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    srgb: bool,
}
impl Gpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, target: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PDF tile shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("packed.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PDF tile"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            srgb: target.is_srgb(),
        }
    }
    pub fn upload(
        &self,
        size: [u32; 2],
        enc: Encoding,
        data: &[u8],
        reuse: Option<Arc<Image>>,
    ) -> Arc<Image> {
        let width = enc.width(size[0]);
        let pitch = width * enc.stride() as u32;
        let height = data.len() as u32 / pitch;
        let format = match enc.stride() {
            1 => wgpu::TextureFormat::R8Uint,
            2 => wgpu::TextureFormat::R16Uint,
            _ => wgpu::TextureFormat::Rgba8Uint,
        };
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let image = reuse
            .filter(|v| {
                v.texture.size() == extent && v.texture.format() == format && v.size == size
            })
            .unwrap_or_else(|| {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("PDF pixels"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("PDF rect"),
                    size: 32,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("PDF binding"),
                    layout: &self.pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                &texture.create_view(&Default::default()),
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: uniform.as_entire_binding(),
                        },
                    ],
                });
                Arc::new(Image {
                    texture,
                    uniform,
                    group,
                    pipeline: self.pipeline.clone(),
                    encoding: enc,
                    size,
                    srgb: self.srgb,
                })
            });
        self.queue.write_texture(
            image.texture.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: None,
            },
            extent,
        );
        if image.encoding == enc {
            image
        } else {
            Arc::new(Image {
                encoding: enc,
                ..(*image).clone()
            })
        }
    }
}
#[derive(Clone)]
pub struct Image {
    texture: wgpu::Texture,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    pub encoding: Encoding,
    pub size: [u32; 2],
    srgb: bool,
}
impl Image {
    pub fn draw(self: &Arc<Self>, painter: &egui::Painter, rect: Rect) {
        if rect.is_positive() && painter.clip_rect().intersects(rect) {
            painter.add(Callback::new_paint_callback(
                rect,
                Draw {
                    image: self.clone(),
                    rect,
                },
            ));
        }
    }
}
struct Draw {
    image: Arc<Image>,
    rect: Rect,
}

#[test]
#[ignore = "Requires a hardware adapter for readback"]
fn gpu_pixels_match_rgba_including_clipped_edges() {
    use eframe::egui_wgpu::Renderer;
    use egui::{pos2, vec2};
    use pdf_core::pixels::compact;
    let instance = wgpu::Instance::new(&Default::default());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let mut config = wgpu::DeviceDescriptor::default();
    config.required_limits.max_non_sampler_bindings = 2048;
    let (device, queue) = pollster::block_on(adapter.request_device(&config)).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let gpu = Gpu::new(&device, &queue, format);
    let size = wgpu::Extent3d {
        width: 128,
        height: 64,
        depth_or_array_layers: 1,
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 128 * 64 * 4,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut renderer = Renderer::new(&device, format, Default::default());
    let screen = ScreenDescriptor {
        size_in_pixels: [128, 64],
        pixels_per_point: 1.,
    };
    let ctx = egui::Context::default();
    for n in [0, 67, 1100, 9000, 500] {
        let original = (0..137 * 72)
            .flat_map(|i| {
                if n == 0 {
                    let y = i as u8;
                    [y, y, y, 255]
                } else {
                    let k = if n == 500 && i > 1000 { 32 } else { i % n };
                    [k as u8, (k >> 8) as u8, 129, 255]
                }
            })
            .collect::<Vec<_>>();
        let mut data = original.clone();
        let enc = compact(&mut data, [137, 72]);
        if n == 500 {
            assert!(matches!(enc, Encoding::Blocks(_)));
        } else {
            assert_eq!(
                enc,
                match n {
                    0 => Encoding::Gray,
                    9000 => Encoding::Rgba,
                    m => Encoding::Indexed(m as u16),
                }
            );
        }
        let image = gpu.upload([137, 72], enc, &data[..enc.bytes([137, 72]).unwrap()], None);
        for scale in [1.0, 2.0] {
            let result = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(128., 64.))),
                    ..Default::default()
                },
                |ctx| {
                    image.draw(
                        &ctx.layer_painter(egui::LayerId::background()),
                        Rect::from_min_size(pos2(-4.75, -2.75), vec2(137., 72.) * scale),
                    )
                },
            );
            let jobs = ctx.tessellate(result.shapes, 1.);
            let mut encoder = device.create_command_encoder(&Default::default());
            let extra = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
            let view = target.create_view(&Default::default());
            {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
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
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &output,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(512),
                        rows_per_image: None,
                    },
                },
                size,
            );
            queue.submit(extra.into_iter().chain([encoder.finish()]));
            let (tx, rx) = std::sync::mpsc::channel();
            output
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            rx.recv().unwrap().unwrap();
            let actual = output.slice(..).get_mapped_range();
            for (y, line) in actual.as_chunks::<512>().0.iter().enumerate() {
                if scale == 1.0 {
                    let start = ((y + 3) * 137 + 5) * 4;
                    assert!(line == &original[start..start + 512], "{enc:?} row {y}");
                } else {
                    for (i, &value) in line.iter().enumerate() {
                        let x = (i / 4) as f32 * 0.5 + 2.125;
                        let y = y as f32 * 0.5 + 1.125;
                        let row = |dy: usize| {
                            let at = ((y as usize + dy) * 137 + x as usize) * 4 + i % 4;
                            original[at] as f32 * (1. - x.fract())
                                + original[at + 4] as f32 * x.fract()
                        };
                        let expected = row(0) * (1. - y.fract()) + row(1) * y.fract();
                        assert!((expected - value as f32).abs() <= 0.501, "{enc:?} {x} {y}");
                    }
                }
            }
            drop(actual);
            output.unmap();
        }
    }
}
impl CallbackTrait for Draw {
    fn prepare(
        &self,
        _: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        _: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        // The viewport may be clipped at any window edge. Sample relative
        // to the original page rect in physical pixels, not the clipped rect.
        let dpi = screen.pixels_per_point;
        let [w, h] = self.image.size;
        let mode = match self.image.encoding {
            Encoding::Gray => 0,
            Encoding::Blocks(_) => 3,
            enc => enc.stride() as u32,
        };
        // Match the rounded viewport at 1:1. This keeps text sharp and
        // lets the shader bypass three lookups per native-resolution pixel.
        // Fractional previews and zoom still interpolate in both dimensions.
        let axis = |lo: f32, hi: f32, pixels: u32| {
            let (a, b) = (lo * dpi, hi * dpi);
            if b.round() - a.round() == pixels as f32 {
                (a.round(), 1.0)
            } else {
                (a, pixels as f32 / ((hi - lo) * dpi))
            }
        };
        let (x, sx) = axis(self.rect.left(), self.rect.right(), w);
        let (y, sy) = axis(self.rect.top(), self.rect.bottom(), h);
        let params = [
            x.to_bits(),
            y.to_bits(),
            sx.to_bits(),
            sy.to_bits(),
            w,
            h,
            mode,
            u32::from(self.image.srgb),
        ];
        queue.write_buffer(&self.image.uniform, 0, bytemuck::cast_slice(&params));
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &CallbackResources,
    ) {
        pass.set_pipeline(&self.image.pipeline);
        pass.set_bind_group(0, &self.image.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
