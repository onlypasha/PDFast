#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod benchmark;
mod cache;
mod instance;
mod native;
mod ui;
mod worker;

fn main() -> eframe::Result {
    #[cfg(not(test))]
    if worker::enter_worker() {
        return Ok(());
    }

    let benchmark = std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--benchmark");
    let mut instance = None;
    let mut unavailable = false;
    let bench_profile = std::env::var_os("PDFAST_BENCH_DESKTOP").filter(|p| !p.is_empty());
    if !benchmark || bench_profile.is_some() {
        let paths = std::env::args_os()
            .skip(if benchmark { 2 } else { 1 })
            .map(Into::into)
            .collect::<Vec<_>>();
        let dir = if benchmark {
            std::path::absolute(bench_profile.unwrap())
        } else {
            instance::directory()
        };
        match dir.and_then(|d| instance::Instance::acquire(d, &paths)) {
            Ok(None) => return Ok(()),
            Ok(owner) => instance = owner,
            Err(_) => unavailable = true,
        }
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    let (restart, pending) = crossbeam_channel::bounded(1);
    let mut desktop = None;
    let options = native::options();
    let result = eframe::run_native(
        "PDFast",
        options,
        Box::new(|cc| {
            let mut app = app::App::new(&cc.egui_ctx);
            if let Some(gpu) = &cc.wgpu_render_state {
                app.cache
                    .enable_gpu(&gpu.device, &gpu.queue, gpu.target_format);
            }
            if let Some(owner) = instance {
                match owner.attach(&cc.egui_ctx) {
                    Ok((profile, task)) => {
                        desktop = Some(task);
                        // Updaters predating ARP sync may have installed this version.
                        // Only a normal UI that owns the profile may reconcile metadata.
                        #[cfg(all(windows, target_arch = "x86_64"))]
                        if !benchmark && let Ok(exe) = std::env::current_exe() {
                            pdf_windows::installer::sync_display_version(
                                &exe,
                                env!("CARGO_PKG_VERSION"),
                            );
                        }
                        app.profile = profile;
                        if let Some(dark) = app.profile.dark {
                            app.dark = dark;
                            cc.egui_ctx.set_theme(if dark {
                                eframe::egui::Theme::Dark
                            } else {
                                eframe::egui::Theme::Light
                            });
                        }
                    }
                    Err(_) => unavailable = true,
                }
            }
            if unavailable {
                app.notice = Some("History and single instance are unavailable in this window.");
            }
            if benchmark {
                println!("desktop,{}", app.profile.connection.is_some());
                Ok(Box::new(benchmark::Benchmark::new(app, cc)))
            } else {
                #[cfg(all(windows, target_arch = "x86_64"))]
                {
                    app.updater = app::update::Updater::new(restart);
                }
                Ok(Box::new(app))
            }
        }),
    );
    if let Some(task) = desktop {
        let _ = task.join();
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    if result.is_ok()
        && let Ok(request) = pending.try_recv()
    {
        request.run();
    }
    result
}
