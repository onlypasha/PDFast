use eframe::{
    egui::{self, Rect},
    egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor},
};
use pdf_core::pixels::Encoding;
use std::{
    num::NonZeroU64,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

const PARAMS_SIZE: u64 = 32;
const INITIAL_UNIFORM_SLOTS: usize = 64;

pub fn format_for(enc: Encoding) -> wgpu::TextureFormat {
    match enc.stride() {
        1 => wgpu::TextureFormat::R8Uint,
        2 => wgpu::TextureFormat::R16Uint,
        _ => wgpu::TextureFormat::Rgba8Uint,
    }
}

pub fn texture_dims(
    size: [u32; 2],
    enc: Encoding,
    data_len: usize,
) -> (u32, u32, u32, wgpu::TextureFormat) {
    let width = enc.width(size[0]);
    let pitch = width * enc.stride() as u32;
    let needed_height = data_len as u32 / pitch;
    let alloc_height = match enc {
        Encoding::Indexed(_) | Encoding::Blocks(_) => needed_height.next_multiple_of(64).min(4096),
        _ => needed_height,
    };
    (width, needed_height, alloc_height, format_for(enc))
}

struct FrameUniforms {
    layout: wgpu::BindGroupLayout,
    stride: u32,
    capacity: usize,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    staged: Vec<u8>,
    last_uploaded: Vec<u8>,
    count: usize,
    flushed: bool,
}

impl FrameUniforms {
    fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let stride = device
            .limits()
            .min_uniform_buffer_offset_alignment
            .max(PARAMS_SIZE as u32);
        let capacity = INITIAL_UNIFORM_SLOTS;
        let (buffer, group) = Self::allocate(device, &layout, stride, capacity);
        Self {
            layout,
            stride,
            capacity,
            buffer,
            group,
            staged: Vec::new(),
            last_uploaded: Vec::new(),
            count: 0,
            flushed: false,
        }
    }

    fn allocate(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        stride: u32,
        capacity: usize,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("PDF frame uniforms"),
            size: capacity as u64 * stride as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PDF frame uniforms binding"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(PARAMS_SIZE),
                }),
            }],
        });
        (buffer, group)
    }
}

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    uniform_layout: wgpu::BindGroupLayout,
    srgb: bool,
}
impl Gpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, target: wgpu::TextureFormat) -> Self {
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PDF texture layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PDF uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(PARAMS_SIZE),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PDF tile layout"),
            bind_group_layouts: &[&texture_layout, &uniform_layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PDF tile shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("packed.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PDF tile"),
            layout: Some(&pipeline_layout),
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
            texture_layout,
            uniform_layout,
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
        let (width, needed_height, alloc_height, format) = texture_dims(size, enc, data.len());
        let pitch = width * enc.stride() as u32;
        let alloc_extent = wgpu::Extent3d {
            width,
            height: alloc_height,
            depth_or_array_layers: 1,
        };
        let write_extent = wgpu::Extent3d {
            width,
            height: needed_height,
            depth_or_array_layers: 1,
        };
        let image = reuse
            .filter(|v| v.reusable_for(width, needed_height, alloc_height, format))
            .unwrap_or_else(|| {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("PDF pixels"),
                    size: alloc_extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("PDF binding"),
                    layout: &self.texture_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &texture.create_view(&Default::default()),
                        ),
                    }],
                });
                Arc::new(Image {
                    texture,
                    group,
                    pipeline: self.pipeline.clone(),
                    uniform_layout: self.uniform_layout.clone(),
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
            write_extent,
        );
        if image.encoding == enc && image.size == size {
            image
        } else {
            Arc::new(Image {
                encoding: enc,
                size,
                ..(*image).clone()
            })
        }
    }
}
#[derive(Clone)]
pub struct Image {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    uniform_layout: wgpu::BindGroupLayout,
    pub encoding: Encoding,
    pub size: [u32; 2],
    srgb: bool,
}
impl Image {
    pub fn reusable_for(
        &self,
        width: u32,
        needed_height: u32,
        alloc_height: u32,
        format: wgpu::TextureFormat,
    ) -> bool {
        let tex_size = self.texture.size();
        self.texture.format() == format
            && tex_size.width == width
            && tex_size.height >= needed_height
            && tex_size.height
                <= alloc_height
                    .saturating_add(128)
                    .max(alloc_height.saturating_mul(2))
    }
    pub fn draw(self: &Arc<Self>, painter: &egui::Painter, rect: Rect) {
        if rect.is_positive() && painter.clip_rect().intersects(rect) {
            painter.add(Callback::new_paint_callback(
                rect,
                Draw {
                    image: self.clone(),
                    rect,
                    slot: AtomicU32::new(0),
                },
            ));
        }
    }
}
struct Draw {
    image: Arc<Image>,
    rect: Rect,
    slot: AtomicU32,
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
    let mut recycled_blocks = None;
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
        if n == 500 {
            recycled_blocks = Some(image.clone());
        }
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

    // Verify (1) bucketed texture reuse across different Blocks heights and
    // (2) drawing multiple tiles in a single frame with dynamic uniform offsets.
    let first = recycled_blocks.unwrap();
    let short_original = (0..100 * 60)
        .flat_map(|i| {
            let k = if i > 800 { 17 } else { i % 350 };
            [k as u8, (k >> 8) as u8, 200, 255]
        })
        .collect::<Vec<_>>();
    let mut short_data = short_original.clone();
    let short_enc = compact(&mut short_data, [100, 60]);
    assert!(matches!(short_enc, Encoding::Blocks(_)));
    let (w, nh, ah, fmt) = texture_dims([100, 60], short_enc, short_enc.bytes([100, 60]).unwrap());
    assert!(first.reusable_for(w, nh, ah, fmt));
    let reused = gpu.upload(
        [100, 60],
        short_enc,
        &short_data[..short_enc.bytes([100, 60]).unwrap()],
        Some(first.clone()),
    );
    assert_eq!(reused.texture, first.texture);
    assert_eq!(reused.size, [100, 60]);

    let left_rgba = [10u8, 20, 30, 255].repeat(64 * 64);
    let right_rgba = [200u8, 150, 100, 255].repeat(64 * 64);
    let left_img = gpu.upload([64, 64], Encoding::Rgba, &left_rgba, None);
    let right_img = gpu.upload([64, 64], Encoding::Rgba, &right_rgba, None);
    let result = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(128., 64.))),
            ..Default::default()
        },
        |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            left_img.draw(&painter, Rect::from_min_size(pos2(0., 0.), vec2(64., 64.)));
            right_img.draw(&painter, Rect::from_min_size(pos2(64., 0.), vec2(64., 64.)));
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
    for line in actual.as_chunks::<512>().0 {
        assert_eq!(&line[0..4], &[10, 20, 30, 255]);
        assert_eq!(&line[256..260], &[200, 150, 100, 255]);
    }
    drop(actual);
    output.unmap();
}
impl CallbackTrait for Draw {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let uniforms = resources
            .entry::<FrameUniforms>()
            .or_insert_with(|| FrameUniforms::new(device, self.image.uniform_layout.clone()));
        if uniforms.flushed {
            uniforms.staged.clear();
            uniforms.count = 0;
            uniforms.flushed = false;
        }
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
        let slot = uniforms.count as u32;
        uniforms.count += 1;
        self.slot.store(slot, Ordering::Relaxed);
        let stride = uniforms.stride as usize;
        let offset = slot as usize * stride;
        uniforms.staged.resize(offset + stride, 0);
        uniforms.staged[offset..offset + PARAMS_SIZE as usize]
            .copy_from_slice(bytemuck::cast_slice(&params));
        Vec::new()
    }
    fn finish_prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(uniforms) = resources.get_mut::<FrameUniforms>() else {
            return Vec::new();
        };
        if uniforms.flushed {
            return Vec::new();
        }
        uniforms.flushed = true;
        if uniforms.count == 0 {
            return Vec::new();
        }
        if uniforms.count > uniforms.capacity {
            uniforms.capacity = uniforms.count.next_power_of_two();
            let (buffer, group) = FrameUniforms::allocate(
                device,
                &uniforms.layout,
                uniforms.stride,
                uniforms.capacity,
            );
            uniforms.buffer = buffer;
            uniforms.group = group;
            uniforms.last_uploaded.clear();
        }
        if uniforms.staged != uniforms.last_uploaded {
            queue.write_buffer(&uniforms.buffer, 0, &uniforms.staged);
            uniforms.last_uploaded.clear();
            uniforms.last_uploaded.extend_from_slice(&uniforms.staged);
        }
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(uniforms) = resources.get::<FrameUniforms>() else {
            return;
        };
        let offset = self.slot.load(Ordering::Relaxed) * uniforms.stride;
        pass.set_pipeline(&self.image.pipeline);
        pass.set_bind_group(0, &self.image.group, &[]);
        pass.set_bind_group(1, &uniforms.group, &[offset]);
        pass.draw(0..3, 0..1);
    }
}
