//! Lossless screen tile encodings. Printing always consumes the original RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Solid,
    Gray,
    Indexed(u16),
    /// An R16 texture with a block directory, palette and non-solid 8×8 blocks.
    Blocks(u16),
    Rgba,
}
const MAX_COLORS: usize = 8192;

impl Encoding {
    pub fn tag(self) -> u16 {
        match self {
            Self::Solid => 1,
            Self::Gray => 0,
            Self::Indexed(n) => n,
            Self::Blocks(rows) => 0x8000 | rows,
            Self::Rgba => u16::MAX,
        }
    }
    pub fn from_tag(tag: u16) -> Option<Self> {
        Some(match tag {
            0 => Self::Gray,
            1 => Self::Solid,
            u16::MAX => Self::Rgba,
            0x8001..=0x9000 => Self::Blocks(tag & 0x7fff),
            n if usize::from(n) <= MAX_COLORS => Self::Indexed(n),
            _ => return None,
        })
    }
    pub fn stride(self) -> usize {
        match self {
            Self::Rgba | Self::Solid => 4,
            Self::Indexed(257..) | Self::Blocks(_) => 2,
            _ => 1,
        }
    }
    pub fn width(self, width: u32) -> u32 {
        if matches!(self, Self::Blocks(_)) {
            512
        } else {
            width
        }
    }
    // Append palette bytes in extra rows, keeping the texture width unchanged.
    pub fn bytes(self, [w, h]: [u32; 2]) -> Option<usize> {
        if !crate::security::fits_bitmap([w, h]) {
            return None;
        }
        let (w, h) = (w as usize, h as usize);
        let line = w * self.stride();
        match self {
            Self::Solid => Some(4),
            Self::Blocks(rows) => {
                let bytes = rows as usize * 1024;
                ((1..=4096).contains(&rows)
                    && bytes >= 2 * w.div_ceil(8) * h.div_ceil(8) + 8
                    && bytes < w * h * 2)
                    .then_some(bytes)
            }
            Self::Indexed(n) if (2..=MAX_COLORS).contains(&(n as usize)) => {
                let rows = h + (4 * n as usize).div_ceil(line);
                (rows <= 4096 && rows * line < w * h * 4).then_some(rows * line)
            }
            Self::Indexed(_) => None,
            _ => Some(h * line),
        }
    }
}

// The high bit denotes a constant palette index. Other entries address a
// 64-word block. 15 address bits cover 4 MiB. Fall back to linear indices
// for dense images. Only write here once a linear fallback is guaranteed.
fn blocks(out: &mut [u8], ids: &[u16], colors: &[[u8; 4]], [w, h]: [u32; 2]) -> Option<Encoding> {
    let (w, h) = (w as usize, h as usize);
    let nx = w.div_ceil(8);
    let directory = nx * h.div_ceil(8);
    let start = directory * 2;
    let mut offset = (start + colors.len() * 4).next_multiple_of(128);
    // Require at least 25% savings to pay for the extra lookup.
    let limit = (ids.len() * 3 / 2).min(4096 * 1024);
    if offset >= limit {
        return None;
    }
    let palette = colors.as_flattened();
    out[start..start + palette.len()].copy_from_slice(palette);
    out[start + palette.len()..offset].fill(0);
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let base = by * w + bx;
            let first = ids[base];
            let width = (w - bx).min(8);
            let height = (h - by).min(8);
            let constant = (0..height).all(|y| {
                let pos = base + y * w;
                ids[pos..pos + width].iter().all(|&id| id == first)
            });
            let word = if constant {
                0x8000 | first
            } else {
                if offset + 128 > limit {
                    return None;
                }
                let address = (offset / 128) as u16;
                let block = &mut out[offset..offset + 128];
                if width < 8 || height < 8 {
                    block.fill(0);
                }
                for y in 0..height {
                    let pos = base + y * w;
                    let row = &mut block[16 * y..16 * y + 2 * width];
                    for (dst, id) in row.as_chunks_mut::<2>().0.iter_mut().zip(&ids[pos..]) {
                        *dst = id.to_le_bytes();
                    }
                }
                offset += 128;
                address
            };
            let i = 2 * (by / 8 * nx + bx / 8);
            out[i..i + 2].copy_from_slice(&word.to_le_bytes());
        }
    }
    let end = offset.next_multiple_of(1024);
    if end > limit {
        return None;
    }
    out[offset..end].fill(0);
    Some(Encoding::Blocks((end / 1024) as u16))
}

#[derive(Default)]
pub struct Scratch {
    slots: Vec<u16>,
    palette: Vec<[u8; 4]>,
    ids: Vec<u16>,
}

/// The encoder never rounds colors. If a palette is unsuitable the caller
/// sends the original slice, untouched. Output is stored in the same buffer.
pub fn compact(pixels: &mut [u8], size: [u32; 2]) -> Encoding {
    compact_with(&mut Scratch::default(), pixels, size)
}

pub fn compact_with(scratch: &mut Scratch, pixels: &mut [u8], size: [u32; 2]) -> Encoding {
    if Encoding::Rgba.bytes(size) != Some(pixels.len()) {
        return Encoding::Rgba;
    }
    let count = pixels.len() / 4;
    let first: [u8; 4] = pixels[..4].try_into().unwrap();
    let colors = pixels.as_chunks::<4>().0;
    if colors.iter().all(|p| p == &first) {
        return Encoding::Solid;
    }
    if colors
        .iter()
        .all(|&[r, g, b, a]| r == g && g == b && a == 255)
    {
        for i in 0..count {
            pixels[i] = pixels[i * 4];
        }
        return Encoding::Gray;
    }
    if count < 4096 {
        return Encoding::Rgba;
    }
    // Bound both table size and probes per pixel. Fall back on collisions,
    // noisy photos or transparency. Never grow an attacker-controlled map.
    if scratch.slots.len() != 32768 {
        scratch.slots.resize(32768, u16::MAX);
    } else {
        scratch.slots.fill(u16::MAX);
    }
    scratch.palette.clear();
    scratch.ids.clear();
    if scratch.ids.capacity() * size_of::<u16>() > 512 * 1024
        && count * size_of::<u16>() <= 512 * 1024
    {
        scratch.ids = Vec::new();
    }
    scratch.ids.reserve(count);
    let mut last = None;
    for &c in colors {
        if c[3] != 255 {
            return Encoding::Rgba;
        }
        if let Some((prev, id)) = last
            && prev == c
        {
            scratch.ids.push(id);
            continue;
        }
        let hash = (u32::from_le_bytes(c).wrapping_mul(0x9e3779b1) >> 17) as usize;
        let mut id = u16::MAX;
        for j in 0..24 {
            let slot = &mut scratch.slots[(hash + j) & 32767];
            if *slot == u16::MAX {
                if scratch.palette.len() >= MAX_COLORS {
                    return Encoding::Rgba;
                }
                *slot = scratch.palette.len() as u16;
                scratch.palette.push(c);
            }
            if scratch.palette[*slot as usize] == c {
                id = *slot;
                break;
            }
        }
        if id == u16::MAX {
            return Encoding::Rgba;
        }
        scratch.ids.push(id);
        last = Some((c, id));
    }
    let enc = Encoding::Indexed(scratch.palette.len() as u16);
    let Some(len) = enc.bytes(size) else {
        return Encoding::Rgba;
    };
    let n = count * enc.stride();
    if enc.stride() == 2
        && let Some(packed) = blocks(pixels, &scratch.ids, &scratch.palette, size)
    {
        return packed;
    }
    if enc.stride() == 1 {
        for (p, &id) in pixels[..n].iter_mut().zip(&scratch.ids) {
            *p = id as u8;
        }
    } else {
        for (p, &id) in pixels[..n]
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(&scratch.ids)
        {
            *p = id.to_le_bytes();
        }
    }
    let table = scratch.palette.as_flattened();
    pixels[n..n + table.len()].copy_from_slice(table);
    pixels[n + table.len()..len].fill(0);
    enc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_page_keeps_partial_edge_blocks_and_uniform_runs() {
        let (w, h) = (137usize, 99usize);
        let size = [w as u32, h as u32];
        let mut buf = (0..w * h)
            .flat_map(|i| {
                let k = if i < 1000 || i % w == w - 1 || i / w == h - 1 {
                    i % 750
                } else {
                    20
                };
                [k as u8, (k >> 8) as u8, 150, 255]
            })
            .collect::<Vec<_>>();
        let original = buf.clone();
        let enc = compact(&mut buf, size);
        assert!(matches!(enc, Encoding::Blocks(_)));
        assert_eq!(Encoding::from_tag(enc.tag()), Some(enc));
        buf.truncate(enc.bytes(size).unwrap());
        let word = |i: usize| u16::from_le_bytes([buf[i * 2], buf[i * 2 + 1]]) as usize;
        let nx = w.div_ceil(8);
        for (i, pixel) in original.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (i % w, i / w);
            let block = word(y / 8 * nx + x / 8);
            let id = if block >= 32768 {
                block & 32767
            } else {
                word(block * 64 + (y % 8) * 8 + x % 8)
            };
            let at = 2 * nx * h.div_ceil(8) + id * 4;
            assert_eq!(&buf[at..at + 4], pixel);
        }
        assert_eq!(Encoding::Blocks(4096).bytes(size), None);
        assert_eq!(Encoding::from_tag(0x9001), None);
    }

    #[test]
    fn alpha_and_invalid_sizes_never_produce_lossy_indices() {
        let mut buf = [10, 10, 10, 255].repeat(4096);
        buf[3] = 120;
        let original = buf.clone();
        assert_eq!(compact(&mut buf, [64, 64]), Encoding::Rgba);
        assert_eq!(buf, original);
        assert_eq!(Encoding::Gray.bytes([0, 0]), None);
        assert_eq!(Encoding::Rgba.bytes([4096, 4096]), None);
    }

    #[test]
    fn exact_palette_and_gray_roundtrip() {
        for n in [1, 2, 256, 257, 1100, 9000] {
            let size = [129, 97];
            let mut buf = (0..129 * 97)
                .flat_map(|i| {
                    let k = i % n;
                    [k as u8, (k >> 8) as u8, 7, 255]
                })
                .collect::<Vec<_>>();
            let original = buf.clone();
            let enc = compact(&mut buf, size);
            if n == 9000 {
                assert_eq!(enc, Encoding::Rgba);
                assert_eq!(original, buf);
                continue;
            }
            if n == 1 {
                assert_eq!(enc, Encoding::Solid);
                continue;
            }
            assert_eq!(enc, Encoding::Indexed(n as u16));
            let base = 129 * 97 * enc.stride();
            assert_eq!(Encoding::from_tag(enc.tag()), Some(enc));
            for (i, p) in original.as_chunks::<4>().0.iter().enumerate() {
                let id = if enc.stride() == 1 {
                    buf[i] as usize
                } else {
                    u16::from_le_bytes([buf[i * 2], buf[i * 2 + 1]]) as usize
                };
                let start = base + 4 * id;
                assert_eq!(&buf[start..start + 4], p);
            }
        }
        let mut gray = [0, 0, 0, 255, 48, 48, 48, 255];
        assert_eq!(compact(&mut gray, [2, 1]), Encoding::Gray);
        assert_eq!(&gray[..2], &[0, 48]);
        assert_eq!(Encoding::from_tag(9000), None);
        assert_eq!(Encoding::Indexed(8192).bytes([1, 4096]), None);
    }
}
