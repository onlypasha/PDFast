"""Build an isolated diagnostic viewer, leaving the Cargo cache and production sources intact."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"


def replace(path, changes):
    text = path.read_text(encoding="utf8")
    for old, new in changes:
        if text.count(old) != 1:
            raise ValueError(f"Instrumentation hook changed in {path}: {old}")
        text = text.replace(old, new)
    path.write_text(text, encoding="utf8")


def build(work):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--offline",
         "--filter-platform", "x86_64-pc-windows-msvc"], cwd=ROOT))
    package, = [p for p in metadata["packages"] if p["name"] == "egui-wgpu"]
    if package["version"] != "0.33.3":
        raise ValueError("Review painter hooks before upgrading egui-wgpu")
    for file in ["Cargo.toml", "Cargo.lock"]:
        shutil.copyfile(ROOT / file, work / file)
    shutil.copytree(ROOT / "crates", work / "crates")
    painter = work / "egui-wgpu"
    shutil.copytree(Path(package["manifest_path"]).parent, painter)
    with (work / "Cargo.toml").open("a", encoding="utf8") as f:
        f.write('\n[patch.crates-io]\negui-wgpu = { path = "egui-wgpu" }\n')
    shutil.copyfile(ROOT / "tools/frame_trace.rs", painter / "src/frame_trace.rs")
    with (painter / "src/lib.rs").open("a", encoding="utf8") as f:
        f.write("\npub mod frame_trace;\n")
    time = "crate::frame_trace::timed"
    replace(painter / "src/winit.rs", [
        ("let mut encoder =\n            render_state", f"let mut encoder = {time}(0, || render_state"),
        ('label: Some("encoder"),\n                });', 'label: Some("encoder"),\n                }));'),
        ("render_state.renderer.write();\n            for (id, image_delta)",
         f"{time}(1, || render_state.renderer.write());\n            {time}(2, || for (id, image_delta)"),
        ("}\n\n            renderer.update_buffers(", "});\n\n            renderer.update_buffers("),
        ("let capture = !capture_data.is_empty();",
         "crate::frame_trace::mark(0); let capture = !capture_data.is_empty();"),
        ("let output_frame = surface_state.surface.get_current_texture();",
         "crate::frame_trace::mark(1); let output_frame = surface_state.surface.get_current_texture(); crate::frame_trace::mark(2);"),
        ("let mut capture_buffer = None;", "let query = crate::frame_trace::query(); let mut capture_buffer = None;"),
        ("timestamp_writes: None,", """timestamp_writes: query.as_ref().map(|(set, i)| wgpu::RenderPassTimestampWrites {
            query_set: set, beginning_of_pass_write_index: Some(*i), end_of_pass_write_index: Some(*i + 1),
        }),"""),
        ('profiling::scope!("Queue::submit");', "crate::frame_trace::mark(3);"),
        (".submit(user_cmd_bufs.into_iter().chain([encoded]));",
         ".submit(user_cmd_bufs.into_iter().chain([encoded])); crate::frame_trace::mark(4);"),
        ("output_frame.present();", "crate::frame_trace::mark(5); output_frame.present(); crate::frame_trace::mark(6);"),
    ])
    hooks = [
        ("let mut user_cmd_bufs = Vec::new();", f"{time}(7, || {{ let mut user_cmd_bufs = Vec::new();"),
        ("\n        user_cmd_bufs\n", "\n        user_cmd_bufs })\n"),
    ]
    for prefix, index in [("index", 3), ("vertex", 5)]:
        name = prefix + "_buffer_staging"
        hooks.extend([
            (f"let {name} = queue.write_buffer_with(",
             f"let {name} = {time}({index}, || queue.write_buffer_with("),
            (f");\n\n            let Some(mut {name})", f"));\n\n            let Some(mut {name})"),
            (f"{prefix}_offset += size;\n                    }}\n                    Primitive::Callback(_) => {{}}\n                }}\n            }}",
             f"{prefix}_offset += size;\n                    }}\n                    Primitive::Callback(_) => {{}}\n                }}\n            }}\n            {time}({index + 1}, || drop({name}));"),
        ])
    replace(painter / "src/renderer.rs", hooks)
    app = work / "crates/pdf-app"
    replace(app / "Cargo.toml", [('name = "pdfast"', 'name = "pdfast-trace"')])
    replace(app / "src/native.rs", [
        ("let mut device = descriptor(adapter);", """let mut device = descriptor(adapter);
        assert_eq!(adapter.get_info().backend, wgpu::Backend::Dx12);
        assert!(adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY));
        device.required_features |= wgpu::Features::TIMESTAMP_QUERY;""")])
    replace(app / "src/benchmark.rs", [
        ("use crate::app::", "use eframe::egui_wgpu::frame_trace; use crate::app::"),
        ("let info = gpu.adapter.get_info();", "frame_trace::init(&gpu.device, &gpu.queue); let info = gpu.adapter.get_info();"),
        ("// Some Windows sessions", "frame_trace::mark(7); // Some Windows sessions"),
        ("if let Some(prev) = self.last.replace(now) {", "frame_trace::mark(8); if let Some(prev) = self.last.replace(now) {"),
        ("self.phase = PHASES.len();", "frame_trace::finish(); self.phase = PHASES.len();"),
        ("self.tick += 1;", "self.tick += 1; frame_trace::begin(name);"),
    ])
    subprocess.run(["cargo", "build", "--release", "--offline", "--bin", "pdfast-trace",
                    "--target-dir", str(TARGET)], cwd=work, check=True)


if __name__ == "__main__":
    TARGET.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET, prefix="trace-build-") as work:
        build(Path(work))
