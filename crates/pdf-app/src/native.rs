use crate::ui;
use eframe::egui;

pub fn options() -> eframe::NativeOptions {
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::default();
    let descriptor = setup.device_descriptor.clone();
    setup.power_preference = wgpu::PowerPreference::LowPower;
    setup.device_descriptor = std::sync::Arc::new(move |adapter| {
        let mut device = descriptor(adapter);
        // DX12 reserves the shader-visible heap up front. Only 512 cached
        // textures plus egui and a few in-flight frames need descriptors.
        device.required_limits.max_non_sampler_bindings = 2048;
        device.memory_hints = wgpu::MemoryHints::MemoryUsage;
        device
    });
    eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: setup.into(),
            desired_maximum_frame_latency: Some(1),
            ..Default::default()
        },
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060., 780.])
            .with_min_inner_size([660., 420.])
            .with_drag_and_drop(true)
            .with_icon(ui::app_icon()),
        ..Default::default()
    }
}
