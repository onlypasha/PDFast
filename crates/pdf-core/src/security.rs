pub const MAX_FILE: u64 = 512 * 1024 * 1024;
pub const MAX_PAGES: usize = 20_000;
pub const MAX_PAGE_SIDE: f32 = 100_000.;
pub const MAX_BITMAP_SIDE: u32 = 4096;
pub const MAX_PIXELS: u64 = 4 * 1024 * 1024;

pub fn fits_bitmap([width, height]: [u32; 2]) -> bool {
    width > 0
        && height > 0
        && width <= MAX_BITMAP_SIDE
        && height <= MAX_BITMAP_SIDE
        && u64::from(width) * u64::from(height) <= MAX_PIXELS
}
