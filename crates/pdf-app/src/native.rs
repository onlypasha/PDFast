use crate::ui;
use eframe::egui;

pub fn options() -> eframe::NativeOptions {
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::default();
    #[cfg(windows)]
    {
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
        if pdf_windows::is_remote_session() {
            setup
                .instance_descriptor
                .backend_options
                .dx12
                .latency_waitable_object = wgpu::wgt::Dx12UseFrameLatencyWaitableObject::None;
        }
    }
    let descriptor = setup.device_descriptor.clone();
    setup.power_preference = wgpu::PowerPreference::LowPower;
    setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
        let rank = |kind: wgpu::DeviceType| match kind {
            wgpu::DeviceType::IntegratedGpu => 0,
            wgpu::DeviceType::DiscreteGpu => 1,
            wgpu::DeviceType::Other | wgpu::DeviceType::VirtualGpu => 2,
            wgpu::DeviceType::Cpu => 3,
        };
        adapters
            .iter()
            .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
            .min_by_key(|a| rank(a.get_info().device_type))
            .cloned()
            .ok_or_else(|| "No compatible graphics adapter found.".into())
    }));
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
        run_and_return: true,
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
