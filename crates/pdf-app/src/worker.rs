#[cfg(not(test))]
mod isolated;
use crate::cache::{Key, Upload};
use crossbeam_channel::{Receiver, Sender, bounded};
use eframe::egui::{ColorImage, Context};
#[cfg(not(test))]
pub use isolated::{Document, FAILURE, enter_worker};
#[cfg(test)]
pub use pdf_core::Document;
use pdf_core::{Bookmark, OpenError, PageText, Position, SearchResults, Tile};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub enum Reply {
    Files(Vec<PathBuf>),
    Opened(u64, Result<Arc<Document>, OpenError>, bool),
    Rendered(Key, Option<Upload>),
    Text(u64, usize, Box<PageText>),
    Found(u64, usize, SearchResults),
    Copy(u64, Option<String>),
    Outline(u64, Vec<Bookmark>),
    Preview(u64, Tile, Option<ColorImage>),
}

pub struct Worker {
    pool: rayon::ThreadPool,
    pub(crate) image_decode: Arc<Mutex<()>>,
    ctx: Context,
    tx: Sender<Reply>,
    pub rx: Receiver<Reply>,
}

impl Worker {
    pub fn new(ctx: &Context) -> Self {
        let (tx, rx) = bounded(12);
        Self {
            image_decode: Default::default(),
            pool: rayon::ThreadPoolBuilder::new()
                .num_threads(2)
                .stack_size(8 * 1024 * 1024)
                .build()
                .expect("PDF worker pool"),
            ctx: ctx.clone(),
            tx,
            rx,
        }
    }
    fn submit(&self, job: impl FnOnce() -> Reply + Send + 'static) {
        self.submit_optional(move || Some(job()));
    }
    fn submit_optional(&self, job: impl FnOnce() -> Option<Reply> + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.pool.spawn_fifo(move || {
            if let Some(reply) = job()
                && tx.send(reply).is_ok()
            {
                ctx.request_repaint();
            }
        })
    }
    fn submit_document(
        &self,
        doc: Arc<Document>,
        job: impl FnOnce(&Document) -> Option<Reply> + Send + 'static,
    ) {
        // Closed and parked tabs must not retain an isolated parser while jobs
        // wait behind raster/IPC work. Hold a strong reference only for a
        // running job, and release it before sending on the bounded channel.
        let document = Arc::downgrade(&doc);
        self.submit_optional(move || {
            let doc = document.upgrade()?;
            job(&doc)
        });
    }
    pub fn pick(&self) {
        self.submit(|| {
            Reply::Files(
                catch_unwind(|| {
                    rfd::FileDialog::new()
                        .add_filter("PDF documents", &["pdf"])
                        .pick_files()
                })
                .ok()
                .flatten()
                .unwrap_or_default(),
            )
        });
    }
    pub fn open(&self, id: u64, path: PathBuf, password: String) {
        self.submit(move || {
            let result = catch_unwind(|| Document::open(&path, &password))
                .unwrap_or(Err(OpenError::Failed("Could not decode this document.")));
            Reply::Opened(id, result.map(Arc::new), !password.is_empty())
        });
    }
    pub fn render(&self, key: Key, doc: Arc<Document>, compact: bool) {
        self.raster(key.0, key.1, doc, false, compact);
    }
    pub fn preview(&self, id: u64, tile: Tile, doc: Arc<Document>) {
        self.raster(id, tile, doc, true, false);
    }
    fn raster(&self, id: u64, tile: Tile, doc: Arc<Document>, preview: bool, compact: bool) {
        let decode = self.image_decode.clone();
        let graphics = doc.has_external_graphics(tile.page);
        // Queued raster tasks must not keep a closed or dormant tab alive.
        let document = Arc::downgrade(&doc);
        self.submit(move || {
            let image = catch_unwind(AssertUnwindSafe(|| {
                if !tile.valid() {
                    return None;
                }
                // A tiny output tile can still decode a full-page image. Do
                // not run two such decodes for the sidebar and viewport.
                let _guard = graphics.then(|| decode.lock().unwrap_or_else(|e| e.into_inner()));
                let doc = document.upgrade()?;
                #[cfg(not(test))]
                if compact {
                    let (enc, data) = doc.display(tile)?;
                    return Some(Upload::Screen(enc, data));
                }
                let mut image = ColorImage::filled(
                    tile.size.map(|v| v as usize),
                    eframe::egui::Color32::TRANSPARENT,
                );
                doc.render_into(tile, bytemuck::cast_slice_mut(&mut image.pixels))?;
                #[cfg(test)]
                if compact {
                    let pixels = bytemuck::cast_slice_mut(&mut image.pixels);
                    let enc = pdf_core::pixels::compact(pixels, tile.size);
                    return Some(Upload::Screen(
                        enc,
                        pixels[..enc.bytes(tile.size)?].to_vec(),
                    ));
                }
                Some(Upload::Original(image))
            }))
            .ok()
            .flatten();
            if preview {
                Reply::Preview(
                    id,
                    tile,
                    image.map(|img| match img {
                        Upload::Original(i) => i,
                        _ => unreachable!(),
                    }),
                )
            } else {
                Reply::Rendered((id, tile), image)
            }
        });
    }
    pub fn text(&self, id: u64, page: usize, doc: Arc<Document>) {
        self.submit_document(doc, move |doc| {
            Some(Reply::Text(
                id,
                page,
                Box::new(
                    catch_unwind(AssertUnwindSafe(|| doc.page_text(page))).unwrap_or_default(),
                ),
            ))
        });
    }
    pub fn search(
        &self,
        id: u64,
        doc: Arc<Document>,
        query: String,
        generation: usize,
        token: std::sync::Weak<()>,
    ) {
        self.submit_document(doc, move |doc| {
            if token.strong_count() == 0 {
                return None;
            }
            let result = catch_unwind(AssertUnwindSafe(|| {
                doc.search(&query, || token.strong_count() == 0)
            }))
            .unwrap_or_else(|_| SearchResults {
                incomplete: true,
                ..Default::default()
            });
            // An edit or tab change may have cancelled the running search.
            (token.strong_count() != 0).then_some(Reply::Found(id, generation, result))
        });
    }
    pub fn copy(&self, id: u64, doc: Arc<Document>, first: Position, last: Position) {
        self.submit_document(doc, move |doc| {
            Some(Reply::Copy(
                id,
                catch_unwind(AssertUnwindSafe(|| doc.selection(first, last)))
                    .ok()
                    .flatten(),
            ))
        });
    }
    pub fn outline(&self, id: u64, doc: Arc<Document>) {
        self.submit_document(doc, move |doc| {
            Some(Reply::Outline(
                id,
                catch_unwind(AssertUnwindSafe(|| doc.outline())).unwrap_or_default(),
            ))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn document() -> Arc<Document> {
        Arc::new(
            Document::parse(
                include_bytes!("../../pdf-core/tests/fixtures/navigation.pdf").to_vec(),
                "",
            )
            .unwrap(),
        )
    }

    #[test]
    fn queued_ui_jobs_do_not_keep_parked_documents_alive() {
        let worker = Worker::new(&Context::default());
        let (entered, started) = bounded(2);
        let (release, blocked) = bounded::<()>(0);
        for _ in 0..2 {
            let entered = entered.clone();
            let blocked = blocked.clone();
            worker.pool.spawn_fifo(move || {
                entered.send(()).unwrap();
                let _ = blocked.recv();
            });
        }
        for _ in 0..2 {
            started.recv_timeout(Duration::from_secs(3)).unwrap();
        }

        let doc = document();
        let weak = Arc::downgrade(&doc);
        let token = Arc::new(());
        let pos = Position { page: 0, byte: 0 };
        worker.text(1, 0, doc.clone());
        worker.outline(1, doc.clone());
        worker.copy(1, doc.clone(), pos, pos);
        worker.search(1, doc.clone(), "sample".into(), 1, Arc::downgrade(&token));
        drop(doc);
        let retained = weak.strong_count();
        drop(release);
        assert_eq!(retained, 0, "queued jobs must not pin a parked PDF");
    }

    #[test]
    fn a_live_document_still_delivers_text_and_outline() {
        let worker = Worker::new(&Context::default());
        let doc = document();
        worker.text(7, 0, doc.clone());
        worker.outline(7, doc.clone());
        let replies: Vec<_> = (0..2)
            .map(|_| worker.rx.recv_timeout(Duration::from_secs(3)).unwrap())
            .collect();
        assert!(replies.iter().any(|r| matches!(r, Reply::Text(7, 0, _))));
        assert!(replies.iter().any(|r| matches!(r, Reply::Outline(7, _))));
    }
}
