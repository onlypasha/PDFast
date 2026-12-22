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

// Stream a page as sequential strips in a single IPC call per page.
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
    let rows = (262144 / full[0]).max(1);
    let stride = full[0] as usize * 4;
    let graphics = doc.has_external_graphics(page);
    progress.check()?;
    let waiting = Instant::now();
    let _guard = graphics.then(|| decode.lock().unwrap_or_else(|e| e.into_inner()));
    stats.wait += waiting.elapsed();
    progress.check()?;
    let mut send_err: Option<&'static str> = None;
    let rendering = Instant::now();
    stats.calls = 1;
    let mut handle_band = |y: u32, band: &mut [u8]| {
        if let Err(err) = progress.check() {
            send_err = Some(err);
            return false;
        }
        let converting = Instant::now();
        for pixel in band.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        stats.convert += converting.elapsed();
        let tile = Tile {
            page,
            turns,
            filter: Filter::Original,
            full,
            origin: [0, y],
            size: [full[0], (band.len() / stride) as u32],
        };
        if let Err(err) = send(tile, band) {
            send_err = Some(err);
            return false;
        }
        if progress.cancelled.load(Ordering::Relaxed) {
            send_err = Some(CANCELLED);
            return false;
        }
        true
    };
    #[cfg(not(test))]
    let ok = doc.print_bands(page, turns, full, rows, &mut handle_band);
    #[cfg(test)]
    let ok = {
        let mut scratch = Vec::new();
        doc.render_print_bands(page, turns, full, rows, |y, band| {
            scratch.clear();
            scratch.extend_from_slice(band);
            handle_band(y, &mut scratch)
        })
    };
    stats.raster += rendering.elapsed().saturating_sub(stats.convert);
    if let Some(err) = send_err {
        return Err(err);
    }
    ok.ok_or("Could not render a page for printing.")?;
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
    assert_eq!(stats.calls, 1);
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
    assert!(!doc.page_text(0).text.is_empty());
}
