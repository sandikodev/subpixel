use crate::frame::{LinearFrameSlice, Rect};
use serde::{Deserialize, Serialize};

pub const DEFAULT_TILE_SIZE: u32 = 16;

const K1: u64 = 0x9e37_79b9_7f4a_7c15;
const K2: u64 = 0xbf58_476d_1ce4_e5b9;
const K3: u64 = 0x94d0_49bb_1331_11eb;
const K4: u64 = 0xd6e8_feb8_6659_fd93;

#[inline(always)]
fn read_u64_le(bytes: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
        bytes[off + 4],
        bytes[off + 5],
        bytes[off + 6],
        bytes[off + 7],
    ])
}

/// Mask out undefined padding bytes (`X`) on `Bgrx8`/`Rgbx8` so garbage padding never causes false dirty tiles.
#[inline(always)]
fn pixel_pair_mask(format: crate::frame::PixelFormat) -> u64 {
    match format {
        crate::frame::PixelFormat::Bgra8 | crate::frame::PixelFormat::Rgba8 => u64::MAX,
        crate::frame::PixelFormat::Bgrx8 | crate::frame::PixelFormat::Rgbx8 => {
            0x00ff_ffff_00ff_ffff
        }
    }
}

/// Branchless, high-ILP 64-byte (16px * 4B) row mixer for 16x16 tiles.
#[inline(always)]
fn update_tile_row_64(state: u64, row: &[u8], mask: u64) -> u64 {
    debug_assert!(row.len() == 64);
    let p0 = ((read_u64_le(row, 0) & mask) ^ K1).wrapping_mul((read_u64_le(row, 8) & mask) ^ K2);
    let p1 = ((read_u64_le(row, 16) & mask) ^ K3).wrapping_mul((read_u64_le(row, 24) & mask) ^ K4);
    let p2 = ((read_u64_le(row, 32) & mask) ^ K2).wrapping_mul((read_u64_le(row, 40) & mask) ^ K1);
    let p3 = ((read_u64_le(row, 48) & mask) ^ K4).wrapping_mul((read_u64_le(row, 56) & mask) ^ K3);
    state
        .rotate_left(17)
        .wrapping_add(p0 ^ p1.rotate_left(13) ^ p2.rotate_left(29) ^ p3.rotate_left(41))
}

#[inline(always)]
fn mix_u64(state: u64, word: u64) -> u64 {
    (state.rotate_left(5) ^ word).wrapping_mul(K1)
}

#[inline(always)]
fn finalize_u64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(K2);
    x = (x ^ (x >> 27)).wrapping_mul(K3);
    x ^ (x >> 31)
}

#[inline(always)]
fn update_tile_row_var(mut state: u64, row_slice: &[u8], mask: u64) -> u64 {
    let (chunks, rem) = row_slice.as_chunks::<8>();
    for c in chunks {
        state = mix_u64(state, u64::from_le_bytes(*c) & mask);
    }
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        state = mix_u64(state, u64::from_le_bytes(tail) & mask);
    }
    state
}

/// Summary statistics computed directly from raw linear framebuffer bytes (no PNG encode).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameByteStats {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub total_bytes: usize,
    pub total_pixels: u64,
    pub sampled_pixels: u64,
    pub non_zero_rgb_samples: u64,
    pub mean_luma: f32,
    pub min_luma: u8,
    pub max_luma: u8,
    pub center_pixel_raw: [u8; 4],
}

/// A single changed tile in the fixed grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirtyTile {
    pub grid_x: u16,
    pub grid_y: u16,
    pub rect: Rect,
    pub hash: u64,
}

/// Bounding box extracted from raw byte contrast/edge segmentation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VisualBox {
    pub rect: Rect,
    pub edge_density: f32,
    pub signature: u64,
}

/// Output telemetry of Layer 1 (Byte Buffer Acquisition & Tile Delta).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ByteFrameDelta {
    pub frame_seq: u64,
    pub timestamp_ns: u64,
    pub output_width: u32,
    pub output_height: u32,
    pub tile_size: u32,
    pub total_tiles: usize,
    pub damage_rects: Vec<Rect>,
    pub dirty_tiles: Vec<DirtyTile>,
    pub candidate_boxes: Vec<VisualBox>,
}

/// Stateful 16x16 (configurable) tile-grid hasher using cache-friendly row-major band scanning.
#[derive(Debug, Clone)]
pub struct TileHasher {
    tile_size: u32,
    grid_w: u32,
    grid_h: u32,
    prev_hashes: Vec<u64>,
    band_acc: Vec<u64>,
    has_baseline: bool,
}

impl TileHasher {
    pub fn new(width: u32, height: u32, tile_size: u32) -> Self {
        assert!(tile_size > 0, "tile_size must be > 0");
        let grid_w = width.div_ceil(tile_size);
        let grid_h = height.div_ceil(tile_size);
        let total = (grid_w as usize) * (grid_h as usize);
        Self {
            tile_size,
            grid_w,
            grid_h,
            prev_hashes: vec![0; total],
            band_acc: vec![0; grid_w as usize],
            has_baseline: false,
        }
    }

    pub fn with_default_tile(width: u32, height: u32) -> Self {
        Self::new(width, height, DEFAULT_TILE_SIZE)
    }

    #[inline]
    pub fn total_tiles(&self) -> usize {
        self.prev_hashes.len()
    }

    #[inline]
    pub fn grid_dimensions(&self) -> (u32, u32) {
        (self.grid_w, self.grid_h)
    }

    fn accumulate_band(&mut self, frame: &LinearFrameSlice<'_>, y0: u32, y1: u32) {
        let bpp = frame.format.bytes_per_pixel();
        let stride = frame.stride as usize;
        let ts = self.tile_size;
        let tile_row_bytes = (ts as usize) * bpp;
        let full_tiles_x = (frame.width / ts) as usize;
        let rem_row_bytes = ((frame.width % ts) as usize) * bpp;

        let mask = pixel_pair_mask(frame.format);
        self.band_acc.fill(K1);
        for y in y0..y1 {
            let mut off = (y as usize) * stride;
            if tile_row_bytes == 64 {
                for acc in &mut self.band_acc[..full_tiles_x] {
                    *acc = update_tile_row_64(*acc, &frame.data[off..off + 64], mask);
                    off += 64;
                }
            } else {
                for acc in &mut self.band_acc[..full_tiles_x] {
                    *acc = update_tile_row_var(*acc, &frame.data[off..off + tile_row_bytes], mask);
                    off += tile_row_bytes;
                }
            }
            if rem_row_bytes > 0 {
                let acc = &mut self.band_acc[full_tiles_x];
                *acc = update_tile_row_var(*acc, &frame.data[off..off + rem_row_bytes], mask);
            }
        }
    }

    /// Hash all tiles in `frame` row-major (L1-cache sequential) and update baseline hashes.
    ///
    /// On the first call (no baseline yet), all tiles are marked dirty.
    pub fn diff_frame(&mut self, frame: &LinearFrameSlice<'_>) -> Vec<DirtyTile> {
        let ts = self.tile_size;
        let gw = self.grid_w as usize;
        let mut dirty = Vec::new();

        for gy in 0..self.grid_h {
            let y0 = gy * ts;
            let y1 = (y0 + ts).min(frame.height);
            let th = y1 - y0;
            self.accumulate_band(frame, y0, y1);

            let row_base_idx = (gy as usize) * gw;
            for gx in 0..gw {
                let h = finalize_u64(self.band_acc[gx]);
                let idx = row_base_idx + gx;
                if !self.has_baseline || self.prev_hashes[idx] != h {
                    self.prev_hashes[idx] = h;
                    let x0 = (gx as u32) * ts;
                    let tw = (frame.width - x0).min(ts);
                    dirty.push(DirtyTile {
                        grid_x: gx as u16,
                        grid_y: gy as u16,
                        rect: Rect::new(x0 as i32, y0 as i32, tw, th),
                        hash: h,
                    });
                }
            }
        }

        self.has_baseline = true;
        dirty
    }

    /// Hash all tiles row-major without mutating baseline state (for throughput benchmarking).
    pub fn hash_all_tiles_stateless(&mut self, frame: &LinearFrameSlice<'_>) -> u64 {
        let ts = self.tile_size;
        let gw = self.grid_w as usize;
        let mut xor_acc = 0u64;

        for gy in 0..self.grid_h {
            let y0 = gy * ts;
            let y1 = (y0 + ts).min(frame.height);
            self.accumulate_band(frame, y0, y1);

            for gx in 0..gw {
                xor_acc ^= finalize_u64(self.band_acc[gx]);
            }
        }
        xor_acc
    }
}

/// Compute raw byte & luminance summary directly on `frame`.
pub fn compute_frame_stats(frame: &LinearFrameSlice<'_>, sample_step: u32) -> FrameByteStats {
    let step = sample_step.max(1);
    let bpp = frame.format.bytes_per_pixel();
    let mut sampled_pixels = 0u64;
    let mut non_zero_rgb_samples = 0u64;
    let mut luma_sum = 0u64;
    let mut min_luma = u8::MAX;
    let mut max_luma = 0u8;

    let mut y = 0u32;
    while y < frame.height {
        let row = frame.row(y);
        let mut x = 0u32;
        while x < frame.width {
            let off = (x as usize) * bpp;
            let px = &row[off..off + 4];
            let luma = frame.format.luma_at(px);
            luma_sum += luma as u64;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                non_zero_rgb_samples += 1;
            }
            sampled_pixels += 1;
            x += step;
        }
        y += step;
    }

    let cx = (frame.width / 2) as usize;
    let cy = frame.height / 2;
    let center_row = frame.row(cy);
    let c_off = cx * bpp;
    let center_pixel_raw = [
        center_row[c_off],
        center_row[c_off + 1],
        center_row[c_off + 2],
        center_row[c_off + 3],
    ];

    if sampled_pixels == 0 {
        min_luma = 0;
    }

    FrameByteStats {
        width: frame.width,
        height: frame.height,
        stride: frame.stride,
        total_bytes: frame.stride as usize * frame.height as usize,
        total_pixels: frame.width as u64 * frame.height as u64,
        sampled_pixels,
        non_zero_rgb_samples,
        mean_luma: if sampled_pixels > 0 {
            luma_sum as f32 / sampled_pixels as f32
        } else {
            0.0
        },
        min_luma,
        max_luma,
        center_pixel_raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{OwnedLinearFrame, PixelFormat};

    #[test]
    fn grid_count_matches_1366x768_baseline() {
        let hasher = TileHasher::with_default_tile(1366, 768);
        assert_eq!(hasher.grid_dimensions(), (86, 48));
        assert_eq!(hasher.total_tiles(), 4128);
    }

    #[test]
    fn detects_exact_dirty_tile_on_single_pixel_change() {
        let width = 64u32;
        let height = 48u32;
        let stride = width * 4 + 16; // include stride padding to test stride safety
        let mut frame = OwnedLinearFrame {
            data: vec![0x20; (stride * height) as usize],
            width,
            height,
            stride,
            format: PixelFormat::Bgra8,
            scale_factor: 1.0,
        };

        let mut hasher = TileHasher::with_default_tile(width, height);
        let first = hasher.diff_frame(&frame.as_slice());
        assert_eq!(first.len(), 12); // 4 x 3 tiles

        // Modify stride padding only -> zero dirty tiles
        frame.data[(width * 4 + 4) as usize] = 0xFF;
        assert!(hasher.diff_frame(&frame.as_slice()).is_empty());

        // Modify pixel at (35, 20) -> grid (2, 1)
        let off = 20 * stride as usize + 35 * 4;
        frame.data[off] = 0xEE;
        let second = hasher.diff_frame(&frame.as_slice());
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].grid_x, 2);
        assert_eq!(second[0].grid_y, 1);
        assert_eq!(second[0].rect, Rect::new(32, 16, 16, 16));
    }

    #[test]
    fn frame_stats_calculates_expected_luma() {
        let frame = OwnedLinearFrame {
            data: [100, 100, 100, 255].repeat(32 * 32),
            width: 32,
            height: 32,
            stride: 32 * 4,
            format: PixelFormat::Bgra8,
            scale_factor: 1.0,
        };
        let stats = compute_frame_stats(&frame.as_slice(), 1);
        assert_eq!(stats.total_pixels, 1024);
        assert_eq!(stats.min_luma, 100);
        assert_eq!(stats.max_luma, 100);
        assert!((stats.mean_luma - 100.0).abs() < 0.01);
        assert_eq!(stats.center_pixel_raw, [100, 100, 100, 255]);
    }

    #[test]
    fn ignores_undefined_x_padding_bytes_in_bgrx_and_rgbx() {
        for fmt in [PixelFormat::Bgrx8, PixelFormat::Rgbx8] {
            let mut frame = OwnedLinearFrame {
                data: [40, 80, 120, 0].repeat(32 * 32),
                width: 32,
                height: 32,
                stride: 32 * 4,
                format: fmt,
                scale_factor: 1.0,
            };
            let mut hasher = TileHasher::with_default_tile(32, 32);
            assert_eq!(hasher.diff_frame(&frame.as_slice()).len(), 4);

            // Corrupt padding bytes (byte 3 of every pixel) — must NOT trigger dirty tiles
            for px in frame.data.as_chunks_mut::<4>().0 {
                px[3] = 0xab;
            }
            assert!(hasher.diff_frame(&frame.as_slice()).is_empty());

            // Real RGB change must still be detected immediately
            frame.data[3] = 0x00;
            frame.data[0] = 41;
            let dirty = hasher.diff_frame(&frame.as_slice());
            assert_eq!(dirty.len(), 1);
            assert_eq!(dirty[0].rect, Rect::new(0, 0, 16, 16));
        }
    }
}
