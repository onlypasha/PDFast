use crate::worker::Document;
use eframe::egui::Context;
use pdf_core::{Filter, Tile};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use std::thread::JoinHandle;

type Result<T> = std::result::Result<T, &'static str>;
const CANCELLED: &str = "Printing cancelled.";
#[derive(Default)]
struct Progress {
    page: AtomicUsize,
    cancelled: AtomicBool,
}
impl Progress {
    fn check(&self) -> Result<()> {
        if self.cancelled.load(Ordering::Relaxed) {
            Err(CANCELLED)
        } else {
            Ok(())
        }
    }
}
pub struct Job {
    pub tab: u64,
    progress: Arc<Progress>,
    thread: JoinHandle<Result<()>>,
}
impl Job {
    pub fn cancel(&self) {
        self.progress.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn page(&self) -> usize {
        self.progress.page.load(Ordering::Relaxed)
    }
    pub fn done(&self) -> bool {
        self.thread.is_finished()
    }
    pub fn outcome(self) -> &'static str {
        match self.thread.join() {
            Ok(Ok(())) => "Sent to the print queue.",
            Ok(Err(message)) => message,
            Err(_) => "Could not render the document for printing.",
        }
    }
    pub fn launch(
        ctx: Context,
        tab: u64,
        doc: Arc<Document>,
        title: String,
        current: usize,
        turns: u8,
        decode: Arc<Mutex<()>>,
    ) -> Result<Self> {
        let owner = pdf_windows::active_window();
        let progress = Arc::<Progress>::default();
        let state = progress.clone();
        let thread = std::thread::Builder::new()
            .name("print".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let Some((mut printer, range)) =
                    pdf_windows::choose(owner, doc.sizes.len(), current)?
                else {
                    return Err(CANCELLED);
                };
                state.check()?;
                printer.start(&title)?;
                for page in range {
                    state.check()?;
                    state.page.store(page + 1, Ordering::Relaxed);
                    ctx.request_repaint();
                    printer.begin_page()?;
                    render(&doc, page, turns, &decode, &state, |tile, bytes| {
                        printer.band(tile.full, tile.origin[1], tile.size[1], bytes)
                    })?;
                    state.check()?;
                    printer.end_page()?;
                }
                state.check()?;
                printer.finish()
            })
            .map_err(|_| "Could not start printing.")?;
        Ok(Self {
            tab,
            progress,
            thread,
        })
    }
}

// Benchmark only. Exercise conversion and rasterization without opening a
// printer, creating a spool file, or sending any document to the OS.
pub fn measure(doc: Arc<Document>, decode: Arc<Mutex<()>>) {
    std::thread::Builder::new()
        .name("measure-print".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let start = std::time::Instant::now();
            let mut bands = 0;
            let mut bytes = 0;
            let result = render(&doc, 0, 0, &decode, &Progress::default(), |_, data| {
                bytes += std::hint::black_box(data).len();
                bands += 1;
                Ok(())
            });
            println!(
                "raster,{},{bands},{bytes},{:.2}",
                result.is_ok(),
                start.elapsed().as_secs_f64() * 1000.
            );
            if let Ok(stats) = result {
                println!(
                    "print_work,{},{:.3},{:.3},{:.3}",
                    stats.calls,
                    stats.wait.as_secs_f64() * 1000.,
                    stats.raster.as_secs_f64() * 1000.,
                    stats.convert.as_secs_f64() * 1000.
                );
            }
        })
        .expect("print benchmark");
}

#[derive(Default, Debug, PartialEq)]
struct Stats {
    calls: usize,
    wait: std::time::Duration,
    raster: std::time::Duration,
    convert: std::time::Duration,
}

// Batch image pages to avoid decoding an entire scan for each strip.
// A vector page can use one strip in each process without that penalty.
fn render(
    doc: &Document,
    page: usize,
    turns: u8,
    decode: &Mutex<()>,
    progress: &Progress,
    mut send: impl FnMut(Tile, &[u8]) -> Result<()>,
) -> Result<Stats> {
    use std::time::Instant;
    let mut stats = Stats::default();
    let mut points = doc.sizes[page].ok_or("Invalid page dimensions.")?;
    if turns % 2 == 1 {
        points.swap(0, 1);
    }
    let scale = 2.0f32.min(4096. / points[0].max(points[1]));
    let full = points.map(|n| (n * scale).round().clamp(1., 4096.) as u32);
    let rows = 262144 / full[0];
    let graphics = doc.has_external_graphics(page);
    let batch = if graphics { rows * 4 } else { rows };
    let stride = full[0] as usize * 4;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(stride * batch.min(full[1]) as usize)
        .map_err(|_| "Insufficient memory to print this page.")?;
    for y in (0..full[1]).step_by(batch as usize) {
        progress.check()?;
        let size = [full[0], batch.min(full[1] - y)];
        let tile = Tile {
            page,
            turns,
            filter: Filter::Original,
            full,
            origin: [0, y],
            size,
        };
        pixels.resize((size[0] * size[1] * 4) as usize, 0);
        {
            let waiting = Instant::now();
            let _guard = graphics.then(|| decode.lock().unwrap_or_else(|e| e.into_inner()));
            stats.wait += waiting.elapsed();
            progress.check()?;
            let rendering = Instant::now();
            doc.render_into(tile, &mut pixels)
                .ok_or("Could not render a page for printing.")?;
            stats.raster += rendering.elapsed();
            stats.calls += 1;
        }
        for (index, band) in pixels.chunks_mut(rows as usize * stride).enumerate() {
            progress.check()?;
            let converting = Instant::now();
            for pixel in band.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            stats.convert += converting.elapsed();
            send(
                Tile {
                    origin: [0, y + index as u32 * rows],
                    size: [full[0], (band.len() / stride) as u32],
                    ..tile
                },
                band,
            )?;
        }
    }
    Ok(stats)
}

#[test]
fn raster_matches_whole_rotated_page_and_cancel_stops_between_strips() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pdf-core/tests/fixtures/navigation.pdf");
    let doc = Document::open(&path, "").unwrap();
    let progress = Progress::default();
    let lock = Mutex::new(());
    let mut output = Vec::new();
    let mut whole = None;
    let mut writes = 0;
    let stats = render(&doc, 0, 1, &lock, &progress, |tile, data| {
        writes += 1usize;
        assert!(data.len() <= 1048576);
        assert_eq!(output.len(), (tile.full[0] * tile.origin[1] * 4) as usize);
        output.extend_from_slice(data);
        whole = Some(Tile {
            size: tile.full,
            origin: [0, 0],
            ..tile
        });
        Ok(())
    })
    .unwrap();
    assert!(writes > 4);
    assert_eq!(
        stats.calls,
        if doc.has_external_graphics(0) {
            writes.div_ceil(4)
        } else {
            writes
        }
    );
    for pixel in output.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let expected = doc.render(whole.unwrap()).unwrap();
    assert_eq!(expected.len(), output.len());
    let diff = output.iter().zip(&expected).filter(|(a, b)| a != b).count();
    assert!(diff < expected.len() / 10000, "{diff} different channels");
    let mut count = 0;
    let result = render(&doc, 0, 0, &lock, &progress, |_, _| {
        count += 1;
        progress.cancelled.store(true, Ordering::Relaxed);
        Ok(())
    });
    assert_eq!(result, Err(CANCELLED));
    assert_eq!(count, 1);
}
