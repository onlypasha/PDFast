use hayro::hayro_syntax::{
    Filter,
    object::{Array, Dict, Name, ObjectIdentifier, Stream},
    page::Page,
};
use std::io::{self, Read};

pub const MAX_FILE: u64 = 512 * 1024 * 1024;
pub const MAX_PAGES: usize = 20_000;
pub const TOO_MANY_PAGES: &str = "This PDF exceeds the 20,000 page limit.";
pub const MAX_PAGE_SIDE: f32 = 100_000.;
pub const MAX_BITMAP_SIDE: u32 = 4096;
pub const MAX_PIXELS: u64 = 4 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 8192;
pub const MAX_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;
pub const MAX_BILEVEL_SIDE: u32 = 12_288;
pub const MAX_BILEVEL_PIXELS: u64 = 48 * 1024 * 1024;
pub const MAX_TEXT: usize = 65536;
pub const MAX_HITS: usize = 25000;
pub const MAX_COPY: usize = 4 * 1024 * 1024;
pub const MAX_GLYPHS: usize = 16384;
const MAX_PAGE_STREAMS: usize = 1024;
const MAX_CONTENT: u64 = 16 * 1024 * 1024;
const MAX_INFLATED: u64 = 64 * 1024 * 1024;
pub const MAX_DRAW_PIXELS: u64 = 32 * 1024 * 1024;

pub fn image_pixels(w: u32, h: u32) -> Option<u64> {
    let area = u64::from(w) * u64::from(h);
    (w <= MAX_IMAGE_SIDE && h <= MAX_IMAGE_SIDE && (1..=MAX_IMAGE_PIXELS).contains(&area))
        .then_some(area)
}

pub fn bilevel_image_pixels(w: u32, h: u32) -> Option<u64> {
    let area = u64::from(w) * u64::from(h);
    (w <= MAX_BILEVEL_SIDE && h <= MAX_BILEVEL_SIDE && (1..=MAX_BILEVEL_PIXELS).contains(&area))
        .then_some(area)
}

// Inspect objects through Hayro so indirect references, inherited resources and
// escaped names have the same meaning as in the interpreter. The process limit
// also applies to parsing itself and codecs without a bounded streaming API.
struct Budget {
    streams: usize,
    pixels: u64,
    content: u64,
    inflated: u64,
    ancestors: Vec<ObjectIdentifier>,
    streamable_ccitt: Option<ObjectIdentifier>,
}
impl Budget {
    fn objects(&mut self, dict: &Dict<'_>, depth: usize) -> Option<()> {
        if depth > 16 || dict.len() > self.streams {
            return None;
        }
        for key in dict.keys() {
            // Inspect the reference before resolving it: a cyclic lookup may
            // already have been suppressed by the underlying PDF reader.
            if let Some(id) = dict.get_ref(&key)
                && self.ancestors.contains(&id.into())
            {
                return None;
            }
            if let Some(stream) = dict.get::<Stream<'_>>(key) {
                self.stream(&stream, depth)?;
            }
        }
        Some(())
    }
    fn stream(&mut self, stream: &Stream<'_>, depth: usize) -> Option<()> {
        if depth > 16 {
            return None;
        }
        self.streams = self.streams.checked_sub(1)?;
        if self.ancestors.contains(&stream.obj_id()) {
            return None;
        }
        self.ancestors.push(stream.obj_id());
        let dict = stream.dict();
        let image = dict
            .get::<Name<'_>>(b"Subtype")
            .is_some_and(|name| name.as_str() == "Image");
        if image {
            let w = dict.get::<u32>(b"Width")?;
            let h = dict.get::<u32>(b"Height")?;
            let pixels = if self.streamable_ccitt == Some(stream.obj_id()) {
                bilevel_image_pixels(w, h)?
            } else {
                let p = image_pixels(w, h)?;
                self.pixels = self.pixels.checked_sub(p)?;
                p
            };
            let _ = pixels;
            for key in [b"SMask".as_slice(), b"Mask"] {
                if let Some(id) = dict.get_ref(key)
                    && self.ancestors.contains(&id.into())
                {
                    return None;
                }
                if let Some(mask) = dict.get::<Stream<'_>>(key) {
                    self.stream(&mask, depth + 1)?;
                }
            }
        }
        if let Some(resources) = dict.get::<Dict<'_>>(b"Resources") {
            for kind in [b"XObject".as_slice(), b"Pattern"] {
                if let Some(nested) = resources.get::<Dict<'_>>(kind) {
                    self.objects(&nested, depth + 1)?;
                }
            }
        }
        let filters = stream.filters();
        if filters.len() > 5 {
            return None;
        }
        let limit = if image {
            self.inflated
        } else {
            self.inflated.min(self.content)
        };
        // Count Flate output with a small streaming buffer, never a Vec sized
        // by the document. Other chains remain subject to the worker ceiling.
        let bytes = stream.raw_data();
        if bytes.len() as u64 > MAX_INFLATED {
            return None;
        }
        if image && filters.first() == Some(&Filter::DctDecode) {
            use zune_jpeg::{JpegDecoder, zune_core::bytestream::ZCursor};
            let mut decoder = JpegDecoder::new(ZCursor::new(&*bytes));
            decoder.decode_headers().ok()?;
            let info = decoder.info()?;
            image_pixels(info.width.into(), info.height.into())?;
        }
        let size = if filters.first() == Some(&Filter::FlateDecode) {
            measure_flate(&bytes, limit)?
        } else {
            bytes.len() as u64
        };
        self.inflated = self.inflated.checked_sub(size)?;
        if !image {
            self.content = self.content.checked_sub(size)?;
        }
        self.ancestors.pop();
        Some(())
    }
}

pub(crate) fn check_page(page: &Page<'_>) -> Option<()> {
    let streamable_ccitt = crate::ccitt::streamable_page_image(page).map(|s| s.obj_id);
    let mut budget = Budget {
        streams: MAX_PAGE_STREAMS,
        pixels: MAX_DRAW_PIXELS,
        content: MAX_CONTENT,
        inflated: MAX_INFLATED,
        ancestors: Vec::new(),
        streamable_ccitt,
    };
    let raw = page.raw();
    if let Some(content) = raw.get::<Stream<'_>>(b"Contents") {
        budget.stream(&content, 0)?;
    } else if let Some(parts) = raw.get::<Array<'_>>(b"Contents") {
        for part in parts.filter_iter::<Stream<'_>>() {
            budget.stream(&part, 0)?;
        }
    }
    budget.objects(&page.resources().x_objects, 0)?;
    budget.objects(&page.resources().patterns, 0)?;
    Some(())
}

fn measure_flate(bytes: &[u8], limit: u64) -> Option<u64> {
    let reader = flate2::read::ZlibDecoder::new(bytes);
    let n = io::copy(&mut reader.take(limit + 1), &mut io::sink()).ok()?;
    (n <= limit).then_some(n)
}

#[test]
fn small_stream_limit_stops_at_first_excess_byte() {
    use io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(&[1; 4096]).unwrap();
    let compressed = encoder.finish().unwrap();
    assert_eq!(measure_flate(&compressed, 4096), Some(4096));
    assert_eq!(measure_flate(&compressed, 4095), None);
}

pub fn fits_bitmap([width, height]: [u32; 2]) -> bool {
    width > 0
        && height > 0
        && width <= MAX_BITMAP_SIDE
        && height <= MAX_BITMAP_SIDE
        && u64::from(width) * u64::from(height) <= MAX_PIXELS
}
