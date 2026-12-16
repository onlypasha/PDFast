//! Compiled into a disposable copy of egui-wgpu by build_trace.py.
use std::{cell::RefCell, time::Instant};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> *mut std::ffi::c_void;
    fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
}

fn cycles() -> u64 {
    let mut count = 0;
    // SAFETY: the current thread pseudo-handle is borrowed and the output lives through the call.
    assert_ne!(
        unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut count) },
        0
    );
    count
}

struct Frame {
    phase: &'static str,
    start: Instant,
    cycles: u64,
    marks: [f64; 9],
    upload_parts: [f64; 8],
    next: usize,
}

struct Trace {
    device: wgpu::Device,
    queue: wgpu::Queue,
    queries: wgpu::QuerySet,
    frames: Vec<Frame>,
}

thread_local! {
    static TRACE: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

pub fn init(device: &wgpu::Device, queue: &wgpu::Queue) {
    let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
        label: Some("PDFast frame timings"),
        ty: wgpu::QueryType::Timestamp,
        count: 4096,
    });
    TRACE.with_borrow_mut(|t| {
        *t = Some(Trace {
            device: device.clone(),
            queue: queue.clone(),
            queries,
            frames: Vec::with_capacity(2048),
        })
    });
}

pub fn begin(phase: &'static str) {
    TRACE.with_borrow_mut(|t| {
        let trace = t.as_mut().unwrap();
        assert!(trace.frames.len() < 2048);
        trace.frames.push(Frame {
            phase,
            start: Instant::now(),
            cycles: cycles(),
            marks: [0.; 9],
            upload_parts: [0.; 8],
            next: 0,
        });
    });
}

// Additional marks subdivide the upload stage. Index and vertex writes may be
// skipped if the scene contains no meshes, so leave their counters at zero.
pub(crate) fn timed<T>(index: usize, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = f();
    let ms = start.elapsed().as_secs_f64() * 1000.;
    TRACE.with_borrow_mut(|t| {
        if let Some(frame) = t.as_mut().and_then(|t| t.frames.last_mut()) {
            assert_eq!(frame.next, 1);
            frame.upload_parts[index] += ms;
        }
    });
    result
}

// Marks are cumulative from the end of raw input dispatch, in milliseconds.
pub fn mark(index: usize) {
    TRACE.with_borrow_mut(|t| {
        if let Some(frame) = t.as_mut().and_then(|t| t.frames.last_mut()) {
            assert_eq!(frame.next, index, "missing or duplicate render stage");
            frame.marks[index] = frame.start.elapsed().as_secs_f64() * 1000.;
            frame.next += 1;
            if index == 6 {
                frame.cycles = cycles() - frame.cycles;
            }
        }
    });
}

pub(crate) fn query() -> Option<(wgpu::QuerySet, u32)> {
    TRACE.with_borrow(|t| {
        let t = t.as_ref()?;
        let index = t.frames.len().checked_sub(1)?;
        Some((t.queries.clone(), 2 * index as u32))
    })
}

// Resolve once, after the last measured interval. No mapping, poll or extra submission
// on the frame path. GPU intervals overlap CPU work and are never added to wall time.
pub fn finish() {
    let t = TRACE.with_borrow_mut(Option::take).unwrap();
    let count = 2 * t.frames.len() as u32;
    let size = u64::from(count) * 8;
    let buffer = |usage| {
        t.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    use wgpu::BufferUsages as U;
    let resolved = buffer(U::QUERY_RESOLVE | U::COPY_SRC);
    let staging = buffer(U::COPY_DST | U::MAP_READ);
    let mut encoder = t.device.create_command_encoder(&Default::default());
    encoder.resolve_query_set(&t.queries, 0..count, &resolved, 0);
    encoder.copy_buffer_to_buffer(&resolved, 0, &staging, 0, size);
    t.queue.submit([encoder.finish()]);
    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    t.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    let data = slice.get_mapped_range();
    let period = f64::from(t.queue.get_timestamp_period()) / 1e6;
    for (i, (frame, pair)) in t.frames.iter().zip(data.chunks_exact(16)).enumerate() {
        assert_eq!(frame.next, 9);
        let [start, end] = [0, 8].map(|j| u64::from_le_bytes(pair[j..j + 8].try_into().unwrap()));
        assert!(start != 0 && end >= start, "invalid GPU timestamp");
        let gpu = (end - start) as f64 * period;
        let [
            command,
            lock,
            textures,
            indices,
            index_drop,
            vertices,
            vertex_drop,
            callbacks,
        ] = frame.upload_parts;
        println!(
            "detail,{i},{command:.6},{lock:.6},{textures:.6},{indices:.6},{index_drop:.6},{vertices:.6},{vertex_drop:.6},{callbacks:.6}"
        );
        let [
            ui,
            upload,
            acquire,
            encode,
            submit,
            cleanup,
            present,
            gap,
            total,
        ] = frame.marks;
        println!(
            "trace,{i},{},{total:.6},{ui:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{gpu:.6},{}",
            frame.phase,
            upload - ui,
            acquire - upload,
            encode - acquire,
            submit - encode,
            cleanup - submit,
            present - cleanup,
            gap - present,
            total - gap,
            frame.cycles
        );
    }
}
