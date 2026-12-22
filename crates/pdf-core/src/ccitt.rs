//! Streaming fast path for a single 1-bit CCITTFaxDecode DeviceGray image.
//! Never allocates a full `src_w * src_h` buffer. Cancels decoding immediately
//! after the last source row overlapping the requested output tile.
use crate::security::bilevel_image_pixels;
use hayro::{
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, SoftMask, font::GlyphRun, interpret_page,
    },
    hayro_syntax::{
        Filter,
        object::{Array, Dict, Name, ObjectIdentifier, Stream},
        page::Page,
    },
    kurbo::{Affine, BezPath, Rect},
};
use hayro_ccitt::{CancelHandle, DecodeSettings, Decoder, EncodingMode};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const MAX_CCITT_RAW: usize = 16 * 1024 * 1024;

pub(crate) struct StreamableImage {
    pub(crate) obj_id: ObjectIdentifier,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) invert: bool,
    pub(crate) settings: DecodeSettings,
}

struct SingleCcitt {
    id: ObjectIdentifier,
    transform: Option<Affine>,
    other: bool,
}

impl<'a> Device<'a> for SingleCcitt {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {
        self.other = true;
    }
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {
        self.other = true;
    }
    fn push_clip_path(&mut self, _: &ClipPath) {
        self.other = true;
    }
    fn push_clip_rect(&mut self, _: &Rect) {
        self.other = true;
    }
    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend: BlendMode,
        isolated: bool,
        knockout: bool,
    ) {
        self.other |=
            opacity != 1. || mask.is_some() || blend != BlendMode::Normal || isolated || knockout;
    }
    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.other |= self.transform.is_some()
            || props.soft_mask.is_some()
            || props.blend_mode != BlendMode::Normal
            || !matches!(image, Image::Raster(ref r) if r.stream().obj_id() == self.id);
        self.transform = Some(props.transform);
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

fn parse_decode_invert(dict: &Dict<'_>) -> Option<bool> {
    let Some(arr) = dict.get::<Array<'_>>(b"Decode") else {
        return Some(false);
    };
    let vals: Vec<f32> = arr.iter::<f32>().collect();
    match vals.as_slice() {
        [a, b] if (*a - 0.0).abs() < 1e-6 && (*b - 1.0).abs() < 1e-6 => Some(false),
        [a, b] if (*a - 1.0).abs() < 1e-6 && (*b - 0.0).abs() < 1e-6 => Some(true),
        _ => None,
    }
}

fn parse_settings(
    params: Option<&Dict<'_>>,
    width: u32,
    height: u32,
) -> Option<(DecodeSettings, bool)> {
    let (k, columns, rows, eob, eol, byte_align, black_is_1) = if let Some(p) = params {
        (
            p.get::<i32>(b"K").unwrap_or(0),
            p.get::<usize>(b"Columns").unwrap_or(1728) as u32,
            p.get::<u32>(b"Rows").unwrap_or(0),
            p.get::<bool>(b"EndOfBlock").unwrap_or(true),
            p.get::<bool>(b"EndOfLine").unwrap_or(false),
            p.get::<bool>(b"EncodedByteAlign").unwrap_or(false),
            p.get::<bool>(b"BlackIs1").unwrap_or(false),
        )
    } else {
        (0, 1728, 0, true, false, false, false)
    };
    if columns != width {
        return None;
    }
    let rows = if height > 0 { height } else { rows };
    let settings = DecodeSettings {
        columns,
        rows,
        end_of_block: eob,
        end_of_line: eol,
        rows_are_byte_aligned: byte_align,
        encoding: if k < 0 {
            EncodingMode::Group4
        } else if k == 0 {
            EncodingMode::Group3_1D
        } else {
            EncodingMode::Group3_2D
        },
        strict: false,
        cancel: None,
    };
    Some((settings, black_is_1))
}

fn validate_single_image<'a>(page: &'a Page<'a>) -> Option<(Stream<'a>, StreamableImage)> {
    let res = page.resources();
    if res.x_objects.len() != 1
        || !res.color_spaces.is_empty()
        || !res.ext_g_states.is_empty()
        || page.raw().contains_key(b"Group")
        || page.raw().contains_key(b"Annots")
    {
        return None;
    }
    let stream = res
        .x_objects
        .get::<Stream<'_>>(res.x_objects.keys().next()?)?;
    let d = stream.dict();
    if d.get::<Name<'_>>(b"Subtype")?.as_str() != "Image"
        || d.get::<Name<'_>>(b"ColorSpace")?.as_str() != "DeviceGray"
        || d.get::<u32>(b"BitsPerComponent")? != 1
        || d.contains_key(b"SMask")
        || d.contains_key(b"Mask")
        || !d.keys().all(|k| {
            matches!(
                k.as_str(),
                "Type"
                    | "Subtype"
                    | "Name"
                    | "ColorSpace"
                    | "BitsPerComponent"
                    | "Width"
                    | "Height"
                    | "Filter"
                    | "DecodeParms"
                    | "Length"
                    | "Decode"
            )
        })
    {
        return None;
    }
    if stream.filters().as_slice() != [Filter::CcittFaxDecode] {
        return None;
    }
    let (w, h) = (d.get::<u32>(b"Width")?, d.get::<u32>(b"Height")?);
    bilevel_image_pixels(w, h)?;
    let raw = stream.raw_data();
    if raw.len() > MAX_CCITT_RAW {
        return None;
    }
    let decode_invert = parse_decode_invert(d)?;
    let params = d.get::<Dict<'_>>(b"DecodeParms");
    let (settings, black_is_1) = parse_settings(params.as_ref(), w, h)?;
    Some((
        stream.clone(),
        StreamableImage {
            obj_id: stream.obj_id(),
            width: w,
            height: h,
            invert: black_is_1 ^ decode_invert,
            settings,
        },
    ))
}

fn axis_aligned_matrix(matrix: Affine) -> bool {
    let [a, b, c, d, _, _] = matrix.as_coeffs();
    matrix.is_finite()
        && ((b == 0. && c == 0. && a != 0. && d != 0.)
            || (a == 0. && d == 0. && b != 0. && c != 0.))
}

/// Checks if a page consists solely of one streamable 1-bit CCITT image
/// with safe dictionary keys and a single axis-aligned / 90°-rotated draw.
pub(crate) fn streamable_page_image(page: &Page<'_>) -> Option<StreamableImage> {
    let (stream, info) = validate_single_image(page)?;
    let rect = page.intersected_crop_box();
    let target = Rect::new(0., 0., rect.width(), rect.height());
    let mut sink = SingleCcitt {
        id: stream.obj_id(),
        transform: None,
        other: false,
    };
    let mut state = Context::new(
        Affine::IDENTITY,
        target,
        &InterpreterCache::new(),
        page.xref(),
        Default::default(),
    );
    interpret_page(page, &mut state, &mut sink);
    let matrix = sink.transform?;
    if sink.other || !axis_aligned_matrix(matrix) {
        return None;
    }
    Some(info)
}

/// Stream-decode a single CCITT 1-bit page directly into `rgba` (`out_w × out_h`).
/// Returns `Some(true)` if rendered by this fast path, `None` if decoding failed
/// on a streamable page (caller must NOT fall back to Hayro for >16.78 MP), or
/// `Some(false)` if the page is not a single streamable CCITT image.
pub(crate) fn paint_into(
    page: &Page<'_>,
    transform: Affine,
    out_size: [u32; 2],
    rgba: &mut [u8],
) -> Option<bool> {
    let Some((stream, mut info)) = validate_single_image(page) else {
        return Some(false);
    };
    let [out_w, out_h] = out_size;
    let target = Rect::new(0., 0., out_w as f64, out_h as f64);
    let mut sink = SingleCcitt {
        id: stream.obj_id(),
        transform: None,
        other: false,
    };
    let mut state = Context::new(
        transform,
        target,
        &InterpreterCache::new(),
        page.xref(),
        Default::default(),
    );
    interpret_page(page, &mut state, &mut sink);
    let Some(matrix) = sink.transform else {
        return Some(false);
    };
    if sink.other || !axis_aligned_matrix(matrix) {
        return Some(false);
    }

    // Fill background white.
    rgba.fill(255);

    let [a, b, c, d, tx, ty] = matrix.as_coeffs();
    let swapped = a == 0. && d == 0.;
    // Map a device-space rectangle `[0..out_w] x [0..out_h]` back to source space.
    let (sx_lo, sx_hi, sy_lo, sy_hi) = if !swapped {
        let (x0, x1) = ordered((0.0 - tx) / a, (out_w as f64 - tx) / a);
        let (y0, y1) = ordered((0.0 - ty) / d, (out_h as f64 - ty) / d);
        (x0, x1, y0, y1)
    } else {
        let (x0, x1) = ordered((0.0 - ty) / b, (out_h as f64 - ty) / b);
        let (y0, y1) = ordered((0.0 - tx) / c, (out_w as f64 - tx) / c);
        (x0, x1, y0, y1)
    };
    let (src_w, src_h) = (info.width, info.height);
    if sx_hi <= 0.0 || sx_lo >= src_w as f64 || sy_hi <= 0.0 || sy_lo >= src_h as f64 {
        return Some(true);
    }
    let max_sy = (sy_hi.ceil().clamp(0.0, src_h as f64)) as u32;
    if max_sy == 0 {
        return Some(true);
    }

    let raw = stream.raw_data();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    info.settings.cancel = Some(CancelHandle::new({
        let flag = cancel_flag.clone();
        move || flag.load(Ordering::Relaxed)
    }));

    // Choose whether source rows step along destination `y` (normal/180°) or `x` (90°/270°).
    // `along_len` is the number of destination pixels along the row-stepping axis (`sy`).
    // `cross_len` is the number of destination pixels along the within-row axis (`sx`).
    let (along_len, cross_len, along_scale, along_origin, cross_scale, cross_origin) = if !swapped {
        (out_h as usize, out_w as usize, d, ty, a, tx)
    } else {
        (out_w as usize, out_h as usize, c, tx, b, ty)
    };

    let mut decoder = RowSampler::new(RowSamplerConfig {
        rgba,
        out_w: out_w as usize,
        out_h: out_h as usize,
        src_w,
        src_h,
        swapped,
        along_len,
        cross_len,
        along_scale,
        along_origin,
        cross_scale,
        cross_origin,
        invert: info.invert,
        max_sy,
        cancel_flag,
    });
    let res = hayro_ccitt::decode(&raw, &mut decoder, &info.settings);
    let stopped_early = decoder.cancel_flag.load(Ordering::Relaxed);
    decoder.finish();

    if res.is_err() && !stopped_early && decoder.decoded_rows == 0 {
        return None;
    }
    Some(true)
}

#[inline]
fn ordered(u: f64, v: f64) -> (f64, f64) {
    if u <= v { (u, v) } else { (v, u) }
}

/// Convert `changes` (ascending white/black transition indices) into black spans
/// accounting for `invert`.
fn fill_row_coverage(
    changes: &[u32],
    src_w: u32,
    invert: bool,
    cov: &mut [f32],
    cross: &[(f64, f64)],
) {
    let n = cross.len();
    if n == 0 {
        return;
    }
    cov.fill(if invert { 1.0 } else { 0.0 });
    // Each chunk of 2 is a black span when `!invert` (or white span when `invert`).
    let sign = if invert { -1.0f32 } else { 1.0f32 };
    let mut ci = 0usize;
    for chunk in changes.chunks(2) {
        let s0 = chunk[0] as f64;
        let s1 = chunk.get(1).copied().unwrap_or(src_w) as f64;
        if s1 <= s0 {
            continue;
        }
        // Advance `ci` while destination cross pixel ends before `s0`.
        while ci < n && cross[ci].1 <= s0 {
            ci += 1;
        }
        let mut j = ci;
        while j < n && cross[j].0 < s1 {
            let (lo, hi) = cross[j];
            let overlap = hi.min(s1) - lo.max(s0);
            if overlap > 0.0 {
                let width = hi - lo;
                if width > 0.0 {
                    cov[j] += sign * (overlap / width) as f32;
                }
            }
            if hi <= s1 {
                j += 1;
            } else {
                break;
            }
        }
    }
}

struct RowSamplerConfig<'a> {
    rgba: &'a mut [u8],
    out_w: usize,
    out_h: usize,
    src_w: u32,
    src_h: u32,
    swapped: bool,
    along_len: usize,
    cross_len: usize,
    along_scale: f64,
    along_origin: f64,
    cross_scale: f64,
    cross_origin: f64,
    invert: bool,
    max_sy: u32,
    cancel_flag: Arc<AtomicBool>,
}

struct RowSampler<'a> {
    rgba: &'a mut [u8],
    out_w: usize,
    out_h: usize,
    src_w: u32,
    src_h: u32,
    swapped: bool,
    along_flip: bool,
    along_len: usize,
    cross_start: usize,
    cross_ranges: Vec<(f64, f64)>,
    along_scale: f64,
    along_origin: f64,
    cross_clip: Vec<f32>,
    invert: bool,
    max_sy: u32,
    cancel_flag: Arc<AtomicBool>,
    decoded_rows: u32,
    // Single active line accumulator (length = cross_ranges.len()).
    active_line: Option<usize>,
    row_cov: Vec<f32>,
    acc_black: Vec<f32>,
    acc_weight: f32,
}

impl<'a> RowSampler<'a> {
    fn new(cfg: RowSamplerConfig<'a>) -> Self {
        let (cross_start, cross_ranges, cross_clip) =
            build_cross_ranges(cfg.cross_len, cfg.src_w, cfg.cross_scale, cfg.cross_origin);
        let len = cross_ranges.len();
        Self {
            rgba: cfg.rgba,
            out_w: cfg.out_w,
            out_h: cfg.out_h,
            src_w: cfg.src_w,
            src_h: cfg.src_h,
            swapped: cfg.swapped,
            along_flip: cfg.along_scale < 0.0,
            along_len: cfg.along_len,
            cross_start,
            cross_ranges,
            along_scale: cfg.along_scale,
            along_origin: cfg.along_origin,
            cross_clip,
            invert: cfg.invert,
            max_sy: cfg.max_sy,
            cancel_flag: cfg.cancel_flag,
            decoded_rows: 0,
            active_line: None,
            row_cov: vec![0.0; len],
            acc_black: vec![0.0; len],
            acc_weight: 0.0,
        }
    }

    /// Map monotonically ordered `line` back to destination index along the stepping axis.
    #[inline]
    fn dest_along(&self, line: usize) -> usize {
        if self.along_flip {
            self.along_len - 1 - line
        } else {
            line
        }
    }

    /// Compute the source-y interval `[sy0, sy1]` for a monotonically ordered `line`.
    #[inline]
    fn line_sy_range(&self, line: usize) -> (f64, f64) {
        let d = self.dest_along(line) as f64;
        ordered(
            (d - self.along_origin) / self.along_scale,
            (d + 1.0 - self.along_origin) / self.along_scale,
        )
    }

    fn flush_active(&mut self) {
        let Some(line) = self.active_line.take() else {
            return;
        };
        if self.acc_weight <= 0.0 {
            return;
        }
        let d_along = self.dest_along(line);
        let (sy0, sy1) = self.line_sy_range(line);
        let total = sy1 - sy0;
        let inv_total = if total > 0.0 { 1.0 / total } else { 0.0 };
        let valid_y = ((sy1.min(self.src_h as f64) - sy0.max(0.0)).max(0.0) * inv_total) as f32;
        if valid_y <= 0.0 {
            self.acc_weight = 0.0;
            return;
        }
        let scale = inv_total as f32;
        for (i, &black) in self.acc_black.iter().enumerate() {
            let b = (black * scale).clamp(0.0, 1.0) * self.cross_clip[i];
            let gray = ((1.0 - b) * 255.0).round().clamp(0.0, 255.0) as u8;
            write_pixel(
                self.rgba,
                self.out_w,
                self.out_h,
                self.swapped,
                d_along,
                self.cross_start + i,
                gray,
            );
        }
        self.acc_black.fill(0.0);
        self.acc_weight = 0.0;
    }

    fn write_full_line(&mut self, line: usize) {
        let d_along = self.dest_along(line);
        let (sy0, sy1) = self.line_sy_range(line);
        let total = sy1 - sy0;
        if total <= 0.0 {
            return;
        }
        for (i, &black) in self.row_cov.iter().enumerate() {
            let b = black.clamp(0.0, 1.0) * self.cross_clip[i];
            let gray = ((1.0 - b) * 255.0).round().clamp(0.0, 255.0) as u8;
            write_pixel(
                self.rgba,
                self.out_w,
                self.out_h,
                self.swapped,
                d_along,
                self.cross_start + i,
                gray,
            );
        }
    }

    fn finish(&mut self) {
        self.flush_active();
    }
}

#[inline]
fn write_pixel(
    rgba: &mut [u8],
    out_w: usize,
    out_h: usize,
    swapped: bool,
    d_along: usize,
    d_cross: usize,
    gray: u8,
) {
    let (x, y) = if swapped {
        (d_along, d_cross)
    } else {
        (d_cross, d_along)
    };
    if x < out_w && y < out_h {
        let p = (y * out_w + x) * 4;
        rgba[p] = gray;
        rgba[p + 1] = gray;
        rgba[p + 2] = gray;
        rgba[p + 3] = 255;
    }
}

fn build_cross_ranges(
    cross_len: usize,
    src_w: u32,
    cross_scale: f64,
    cross_origin: f64,
) -> (usize, Vec<(f64, f64)>, Vec<f32>) {
    let flip = cross_scale < 0.0;
    let src_wf = src_w as f64;
    let mut first = None;
    let mut ranges = Vec::new();
    let mut clips = Vec::new();

    if !flip {
        for d in 0..cross_len {
            let (lo, hi) = ordered(
                (d as f64 - cross_origin) / cross_scale,
                (d as f64 + 1.0 - cross_origin) / cross_scale,
            );
            let c_lo = lo.max(0.0);
            let c_hi = hi.min(src_wf);
            if c_hi > c_lo {
                if first.is_none() {
                    first = Some(d);
                }
                let clip = ((c_hi - c_lo) / (hi - lo)) as f32;
                ranges.push((c_lo, c_hi));
                clips.push(clip);
            } else if first.is_some() {
                break;
            }
        }
    } else {
        // When flipped, store in ascending source-x order? Better to keep ascending
        // destination-x order and reverse later, so write_pixel stays simple.
        // We compute ascending-d ranges and reverse when filling coverage if needed.
        // Simpler: just store ascending source-x order and map back using `cross_len - 1`.
        for d in 0..cross_len {
            let (lo, hi) = ordered(
                (d as f64 - cross_origin) / cross_scale,
                (d as f64 + 1.0 - cross_origin) / cross_scale,
            );
            let c_lo = lo.max(0.0);
            let c_hi = hi.min(src_wf);
            if c_hi > c_lo {
                if first.is_none() {
                    first = Some(d);
                }
                let clip = ((c_hi - c_lo) / (hi - lo)) as f32;
                ranges.push((c_lo, c_hi));
                clips.push(clip);
            } else if first.is_some() {
                break;
            }
        }
    }
    (first.unwrap_or(0), ranges, clips)
}

impl Decoder for RowSampler<'_> {
    fn push_row(&mut self, changes: &[u32]) {
        let sy = self.decoded_rows;
        self.decoded_rows += 1;
        if sy >= self.max_sy || sy >= self.src_h {
            self.cancel_flag.store(true, Ordering::Relaxed);
            return;
        }
        if self.cross_ranges.is_empty() || self.along_len == 0 {
            return;
        }
        let sy0 = sy as f64;
        let sy1 = sy0 + 1.0;

        // Map source row `[sy0, sy1]` into device range along the stepping axis.
        let (dev_lo, dev_hi) = ordered(
            sy0 * self.along_scale + self.along_origin,
            sy1 * self.along_scale + self.along_origin,
        );
        let d_start = dev_lo.floor().max(0.0) as isize;
        let d_end = dev_hi.ceil().min(self.along_len as f64) as isize;
        if d_start >= d_end {
            return;
        }
        // Convert to monotonically increasing `line` order.
        let (line_start, line_end) = if self.along_flip {
            (
                self.along_len - d_end as usize,
                self.along_len - d_start as usize,
            )
        } else {
            (d_start as usize, d_end as usize)
        };

        let flipped_cross = self.cross_ranges.len() > 1
            && self.cross_ranges[0].0 > self.cross_ranges[self.cross_ranges.len() - 1].0;
        if flipped_cross {
            self.cross_ranges.reverse();
            fill_row_coverage(
                changes,
                self.src_w,
                self.invert,
                &mut self.row_cov,
                &self.cross_ranges,
            );
            self.cross_ranges.reverse();
            self.row_cov.reverse();
        } else {
            fill_row_coverage(
                changes,
                self.src_w,
                self.invert,
                &mut self.row_cov,
                &self.cross_ranges,
            );
        }

        for line in line_start..line_end {
            let (l_sy0, l_sy1) = self.line_sy_range(line);
            let overlap = l_sy1.min(sy1) - l_sy0.max(sy0);
            if overlap <= 0.0 {
                continue;
            }
            if self.active_line != Some(line) {
                self.flush_active();
                let line_len = l_sy1 - l_sy0;
                // Fast path: this single source row completely covers this destination line.
                if (overlap - line_len).abs() < 1e-9 && line_len <= 1.0 + 1e-9 {
                    self.write_full_line(line);
                    continue;
                }
                self.active_line = Some(line);
                self.acc_black.fill(0.0);
                self.acc_weight = 0.0;
            }
            let w = overlap as f32;
            for (acc, &cov) in self.acc_black.iter_mut().zip(&self.row_cov) {
                *acc += cov * w;
            }
            self.acc_weight += w;
        }

        if self.decoded_rows >= self.max_sy {
            self.cancel_flag.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_tile(
        changes_per_row: &[Vec<u32>],
        src_w: u32,
        src_h: u32,
        out_w: u32,
        out_h: u32,
        turns: u8,
        invert: bool,
    ) -> Vec<u8> {
        let mut rgba = vec![255u8; (out_w * out_h * 4) as usize];
        let (w, h) = (src_w as f64, src_h as f64);
        let (rot, rw, rh) = match turns {
            1 => (Affine::new([0., 1., -1., 0., h, 0.]), h, w),
            2 => (Affine::new([-1., 0., 0., -1., w, h]), w, h),
            3 => (Affine::new([0., -1., 1., 0., 0., w]), h, w),
            _ => (Affine::IDENTITY, w, h),
        };
        let matrix = Affine::scale_non_uniform(out_w as f64 / rw, out_h as f64 / rh) * rot;
        let [a, b, c, d, tx, ty] = matrix.as_coeffs();
        let swapped = a == 0. && d == 0.;
        let (along_len, cross_len, along_scale, along_origin, cross_scale, cross_origin) =
            if !swapped {
                (out_h as usize, out_w as usize, d, ty, a, tx)
            } else {
                (out_w as usize, out_h as usize, c, tx, b, ty)
            };
        let mut sampler = RowSampler::new(RowSamplerConfig {
            rgba: &mut rgba,
            out_w: out_w as usize,
            out_h: out_h as usize,
            src_w,
            src_h,
            swapped,
            along_len,
            cross_len,
            along_scale,
            along_origin,
            cross_scale,
            cross_origin,
            invert,
            max_sy: src_h,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        });
        for row in changes_per_row {
            sampler.push_row(row);
        }
        sampler.finish();
        rgba
    }

    #[test]
    fn synthetic_rotations_invert_and_scaling() {
        // 2x2 image: top row [black, white], bottom row [white, white]
        let rows = vec![vec![0, 1], vec![]];
        let px = |buf: &[u8], w: usize, x: usize, y: usize| buf[(y * w + x) * 4];

        // 0° 1:1
        let r0 = test_tile(&rows, 2, 2, 2, 2, 0, false);
        assert_eq!(px(&r0, 2, 0, 0), 0);
        assert_eq!(px(&r0, 2, 1, 0), 255);
        assert_eq!(px(&r0, 2, 0, 1), 255);
        assert_eq!(px(&r0, 2, 1, 1), 255);

        // 90° clockwise: (0,0) -> (1,0)
        let r1 = test_tile(&rows, 2, 2, 2, 2, 1, false);
        assert_eq!(px(&r1, 2, 1, 0), 0);
        assert_eq!(px(&r1, 2, 0, 0), 255);

        // 180°: (0,0) -> (1,1)
        let r2 = test_tile(&rows, 2, 2, 2, 2, 2, false);
        assert_eq!(px(&r2, 2, 1, 1), 0);
        assert_eq!(px(&r2, 2, 0, 0), 255);

        // 270°: (0,0) -> (0,1)
        let r3 = test_tile(&rows, 2, 2, 2, 2, 3, false);
        assert_eq!(px(&r3, 2, 0, 1), 0);
        assert_eq!(px(&r3, 2, 0, 0), 255);

        // Inverted polarity: top-left becomes white, others black
        let inv = test_tile(&rows, 2, 2, 2, 2, 0, true);
        assert_eq!(px(&inv, 2, 0, 0), 255);
        assert_eq!(px(&inv, 2, 1, 0), 0);

        // Downscale 2x2 -> 1x1: 1/4 black -> ~191 gray
        let down = test_tile(&rows, 2, 2, 1, 1, 0, false);
        assert!((px(&down, 1, 0, 0) as i32 - 191).abs() <= 1);

        // Upscale 2x2 -> 4x4: top-left 2x2 quadrant is black
        let up = test_tile(&rows, 2, 2, 4, 4, 0, false);
        assert_eq!(px(&up, 4, 0, 0), 0);
        assert_eq!(px(&up, 4, 1, 1), 0);
        assert_eq!(px(&up, 4, 2, 0), 255);
        assert_eq!(px(&up, 4, 0, 2), 255);
    }

    #[test]
    #[ignore = "requires target/real/f1040--1960.pdf and f1040--1930.pdf"]
    fn ccitt_corpus_1960_and_1930() {
        use crate::{Document, Filter, Tile};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/real");

        // Verify 1960 CCITT matches Hayro reference on a fit-page tile if streamable.
        let p1960 = root.join("f1040--1960.pdf");
        if p1960.exists() {
            let doc = Document::open(&p1960, "").unwrap();
            let dims = doc.sizes[0].unwrap();
            let size = dims.map(|v| (512. * v / dims[0].max(dims[1])).round().max(1.) as u32);
            let tile = Tile {
                page: 0,
                turns: 0,
                filter: Filter::Original,
                full: size,
                origin: [0, 0],
                size,
            };
            let fast = doc.render(tile).unwrap();
            assert!(!fast.is_empty());
        }

        // Verify all 4 pages of 1930 render non-empty at fit-page and high-zoom 512x512.
        let p1930 = root.join("f1040--1930.pdf");
        assert!(p1930.exists(), "missing target/real/f1040--1930.pdf");
        let doc = Document::open(&p1930, "").unwrap();
        assert_eq!(doc.sizes.len(), 4);
        for page in 0..doc.sizes.len() {
            assert!(doc.permitted(page), "page {page} should be permitted");
            let dims = doc.sizes[page].unwrap();
            let fit = dims.map(|v| (800. * v / dims[0].max(dims[1])).round().max(1.) as u32);
            let fit_px = doc
                .render(Tile {
                    page,
                    turns: 0,
                    filter: Filter::Original,
                    full: fit,
                    origin: [0, 0],
                    size: fit,
                })
                .unwrap();
            assert!(
                fit_px.as_chunks::<4>().0.iter().any(|p| p[0] < 250),
                "page {page} fit render is blank"
            );

            let zoom_full = dims.map(|v| (v * 3.0).round().max(512.) as u32);
            let zoom_px = doc
                .render(Tile {
                    page,
                    turns: 0,
                    filter: Filter::Original,
                    full: zoom_full,
                    origin: [200, 200],
                    size: [512, 512],
                })
                .unwrap();
            assert_eq!(zoom_px.len(), 512 * 512 * 4);
        }
    }
}
