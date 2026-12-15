//! Fast path for a single opaque JPEG, after Document::permitted. Let the
//! interpreter decide visibility and transforms. Never discard other marks.
use crate::security::image_pixels;
use hayro::{
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, RectExt, SoftMask, font::GlyphRun, interpret_page,
    },
    hayro_syntax::{
        Filter,
        object::{Name, ObjectIdentifier, Stream},
        page::Page,
    },
    kurbo::{Affine, BezPath, Rect},
    vello_cpu::{
        Image as PaintImage, ImageSource, PixelMetadata, Pixmap, RenderContext,
        peniko::{Extend, ImageQuality, ImageSampler},
    },
};
use std::sync::Arc;
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
};

struct SingleImage {
    id: ObjectIdentifier,
    transform: Option<Affine>,
    other: bool,
}
impl<'a> Device<'a> for SingleImage {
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
            || !matches!(image,Image::Raster(ref r) if r.stream().obj_id()==self.id);
        self.transform = Some(props.transform);
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

// Only accept a complete ASCII85 wrapper. Limit scratch space independently
// of the PDF stream's declared length and guard against 'z' expansion.
fn ascii85(data: &[u8]) -> Option<Vec<u8>> {
    const CAP: usize = 4 * 1024 * 1024;
    if data.len() > CAP {
        return None;
    }
    let data = data.trim_ascii_end().strip_suffix(b"~>")?;
    let mut out = Vec::with_capacity(data.len());
    let (mut n, mut value) = (0, 0u32);
    for &b in data {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'z' && n == 0 {
            if out.len() > CAP - 4 {
                return None;
            }
            out.extend_from_slice(&[0; 4]);
            continue;
        }
        if !(b'!'..=b'u').contains(&b) {
            return None;
        }
        value = value.checked_mul(85)?.checked_add((b - b'!') as u32)?;
        n += 1;
        if n == 5 {
            if out.len() > CAP - 4 {
                return None;
            }
            out.extend_from_slice(&value.to_be_bytes());
            n = 0;
            value = 0;
        }
    }
    if n == 1 || out.len() > CAP - 4 {
        return None;
    }
    if n > 1 {
        for _ in n..5 {
            value = value.checked_mul(85)?.checked_add(84)?;
        }
        out.extend_from_slice(&value.to_be_bytes()[..n - 1]);
    }
    Some(out)
}

pub(crate) fn paint(page: &Page<'_>, transform: Affine, ctx: &mut RenderContext) -> bool {
    let Some((pixmap, matrix)) = single(page, transform, ctx) else {
        return false;
    };
    let (w, h) = (pixmap.width(), pixmap.height());
    ctx.set_aliasing_threshold(Some(1));
    ctx.set_transform(matrix);
    ctx.set_paint(PaintImage {
        image: ImageSource::Pixmap(Arc::new(pixmap)),
        sampler: ImageSampler {
            x_extend: Extend::Pad,
            y_extend: Extend::Pad,
            quality: ImageQuality::Low,
            alpha: 1.,
        },
    });
    ctx.fill_rect(&Rect::new(0., 0., w as f64, h as f64));
    true
}

fn single(page: &Page<'_>, transform: Affine, ctx: &RenderContext) -> Option<(Pixmap, Affine)> {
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
        || d.get::<Name<'_>>(b"ColorSpace")?.as_str() != "DeviceRGB"
        || d.get::<u32>(b"BitsPerComponent")? != 8
        || !d.keys().all(|k| {
            matches!(
                k.as_str(),
                "Type"
                    | "Subtype"
                    | "ColorSpace"
                    | "BitsPerComponent"
                    | "Width"
                    | "Height"
                    | "Filter"
                    | "Length"
            )
        })
    {
        return None;
    }
    let (w, h) = (d.get::<u32>(b"Width")?, d.get::<u32>(b"Height")?);
    image_pixels(w, h)?;
    let target = Rect::new(0., 0., ctx.width() as f64, ctx.height() as f64);
    let crop = transform.transform_rect_bbox(page.intersected_crop_box().to_kurbo());
    if !crop.inflate(1. / 256., 1. / 256.).contains_rect(target) {
        return None;
    }
    let mut sink = SingleImage {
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
    let matrix = sink.transform?;
    let [a, b, c, e, _, _] = matrix.as_coeffs();
    if sink.other
        || !matrix.is_finite()
        || !((b == 0. && c == 0.) || (a == 0. && e == 0.))
        || a.hypot(b) < 1.
        || c.hypot(e) < 1.
    {
        return None;
    }
    let raw = stream.raw_data();
    let unwrapped;
    let bytes = match stream.filters().as_slice() {
        [Filter::DctDecode] => raw.as_ref(),
        [Filter::Ascii85Decode, Filter::DctDecode] => {
            unwrapped = ascii85(&raw)?;
            &unwrapped
        }
        _ => return None,
    };
    let opts = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(w as usize)
        .set_max_height(h as usize);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
    decoder.decode_headers().ok()?;
    let info = decoder.info()?;
    if (
        u32::from(info.width),
        u32::from(info.height),
        info.components,
    ) != (w, h, 3)
        || info.sof != Default::default()
        || !matches!(
            decoder.input_colorspace()?,
            ColorSpace::YCbCr | ColorSpace::RGB
        )
    {
        return None;
    }
    let rgba = decoder.decode().ok()?;
    if rgba.len() != w as usize * h as usize * 4 {
        return None;
    }
    let pixmap = Pixmap::from_parts(
        rgba,
        w as u16,
        h as u16,
        PixelMetadata {
            may_have_transparency: false,
            ..Default::default()
        },
    );
    Some((pixmap, matrix))
}

#[test]
fn ascii85_requires_valid_termination_and_groups() {
    assert_eq!(ascii85(b"87cURD_*#TDfTZ)+T~>").unwrap(), b"Hello, world!");
    assert_eq!(ascii85(b"z~>").unwrap(), [0; 4]);
    for bad in [b"z".as_slice(), b"!!!!!x~>", b"uuuuu~>", b"!~>", b"!z~>"] {
        assert!(ascii85(bad).is_none());
    }
}
