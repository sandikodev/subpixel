use crate::delta::{DirtyTile, VisualBox};
use crate::frame::{LinearFrameSlice, Rect};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const CELL_SIZE: u32 = 16;

/// Detailed inspection summary for a bounded rectangle inside a linear frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchInspection {
    pub rect: Rect,
    pub mean_luma: f32,
    pub min_luma: u8,
    pub max_luma: u8,
    pub edge_density: f32,
    pub dominant_rgba: [u8; 4],
    pub non_uniform_ratio: f32,
}

/// Extract visual candidate bounding boxes directly from raw byte luminance gradients.
///
/// Used when semantic accessibility trees are absent (terminals, canvas, scrcpy, Redox OS)
/// and for cross-validating OS accessibility bounding boxes against actual rendered pixels.
pub fn extract_visual_boxes(
    frame: &LinearFrameSlice<'_>,
    dirty_filter: Option<&[DirtyTile]>,
    max_boxes: usize,
) -> Vec<VisualBox> {
    if frame.width < 4 || frame.height < 4 || max_boxes == 0 {
        return Vec::new();
    }

    let gw = frame.width.div_ceil(CELL_SIZE) as usize;
    let gh = frame.height.div_ceil(CELL_SIZE) as usize;
    let total_cells = gw * gh;

    let mut active = vec![false; total_cells];
    let mut cell_energy = vec![0.0f32; total_cells];
    let mut cell_sig = vec![0u64; total_cells];

    // If dirty_filter is supplied and small, restrict scan to a 1-cell halo around dirty tiles;
    // otherwise scan the full frame cleanly at 2px step.
    let mut scan_mask = if let Some(dirty) = dirty_filter {
        if !dirty.is_empty() && dirty.len() * 4 < total_cells {
            let mut mask = vec![false; total_cells];
            for tile in dirty {
                let gx0 = (tile.grid_x as usize).saturating_sub(1);
                let gy0 = (tile.grid_y as usize).saturating_sub(1);
                let gx1 = (tile.grid_x as usize + 1).min(gw - 1);
                let gy1 = (tile.grid_y as usize + 1).min(gh - 1);
                for gy in gy0..=gy1 {
                    for gx in gx0..=gx1 {
                        mask[gy * gw + gx] = true;
                    }
                }
            }
            Some(mask)
        } else {
            None
        }
    } else {
        None
    };

    let bpp = frame.format.bytes_per_pixel();
    for gy in 0..gh {
        let y0 = (gy as u32) * CELL_SIZE;
        let y1 = (y0 + CELL_SIZE).min(frame.height).saturating_sub(2);
        for gx in 0..gw {
            let idx = gy * gw + gx;
            if let Some(ref mask) = scan_mask
                && !mask[idx]
            {
                continue;
            }
            let x0 = (gx as u32) * CELL_SIZE;
            let x1 = (x0 + CELL_SIZE).min(frame.width).saturating_sub(2);
            if x1 <= x0 || y1 <= y0 {
                continue;
            }

            let mut high_grad = 0u32;
            let mut samples = 0u32;
            let mut sig: u64 = 0x9e37_79b9_7f4a_7c15;

            let mut y = y0;
            while y < y1 {
                let row = frame.row(y);
                let row_d1 = frame.row(y + 1);
                let row_d2 = frame.row(y + 2);
                let mut x = x0;
                while x < x1 {
                    let off = (x as usize) * bpp;
                    let c = frame.format.luma_at(&row[off..off + 4]) as i32;
                    let r1 = frame.format.luma_at(&row[off + bpp..off + bpp + 4]) as i32;
                    let r2 = frame.format.luma_at(&row[off + bpp * 2..off + bpp * 2 + 4]) as i32;
                    let d1 = frame.format.luma_at(&row_d1[off..off + 4]) as i32;
                    let d2 = frame.format.luma_at(&row_d2[off..off + 4]) as i32;
                    // Max of 1px and 2px finite differences catches both 1px hairlines and 2px borders.
                    let grad =
                        (c - r1).abs().max((c - r2).abs()) + (c - d1).abs().max((c - d2).abs());
                    if grad >= 22 {
                        high_grad += 1;
                    }
                    sig = sig.rotate_left(7) ^ (c as u64);
                    samples += 1;
                    x += 2;
                }
                y += 2;
            }

            if samples > 0 {
                let density = high_grad as f32 / samples as f32;
                cell_energy[idx] = density;
                cell_sig[idx] = sig;
                if density >= 0.08 {
                    active[idx] = true;
                }
            }
        }
    }
    let _ = scan_mask.take();

    // Connected-component clustering across 8-connected cells
    let mut visited = vec![false; total_cells];
    let mut boxes = Vec::new();
    let mut queue = VecDeque::new();

    for sy in 0..gh {
        for sx in 0..gw {
            let start = sy * gw + sx;
            if !active[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.push_back((sx, sy));

            let mut min_gx = sx;
            let mut max_gx = sx;
            let mut min_gy = sy;
            let mut max_gy = sy;
            let mut sum_energy = 0.0f32;
            let mut count = 0u32;
            let mut comp_sig = 0u64;

            while let Some((cx, cy)) = queue.pop_front() {
                let cidx = cy * gw + cx;
                min_gx = min_gx.min(cx);
                max_gx = max_gx.max(cx);
                min_gy = min_gy.min(cy);
                max_gy = max_gy.max(cy);
                sum_energy += cell_energy[cidx];
                comp_sig ^= cell_sig[cidx].rotate_left(count % 61);
                count += 1;

                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = cx as isize + dx;
                        let ny = cy as isize + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < gw && (ny as usize) < gh {
                            let nidx = (ny as usize) * gw + (nx as usize);
                            if active[nidx] && !visited[nidx] {
                                visited[nidx] = true;
                                queue.push_back((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }

            let rx = (min_gx as u32) * CELL_SIZE;
            let ry = (min_gy as u32) * CELL_SIZE;
            let rx2 = (((max_gx + 1) as u32) * CELL_SIZE).min(frame.width);
            let ry2 = (((max_gy + 1) as u32) * CELL_SIZE).min(frame.height);
            let rw = rx2.saturating_sub(rx);
            let rh = ry2.saturating_sub(ry);

            // Filter tiny 1-cell noise while keeping meaningful UI elements
            if rw >= 16 && rh >= 16 && (count >= 2 || sum_energy >= 0.16) {
                boxes.push(VisualBox {
                    rect: Rect::new(rx as i32, ry as i32, rw, rh),
                    edge_density: sum_energy / count.max(1) as f32,
                    signature: comp_sig,
                });
            }
        }
    }

    boxes.sort_by(|a, b| {
        b.edge_density
            .total_cmp(&a.edge_density)
            .then_with(|| a.rect.area().cmp(&b.rect.area()))
    });
    boxes.truncate(max_boxes);
    boxes
}

/// Inspect a local rectangle directly in the raw frame buffer.
pub fn inspect_patch(frame: &LinearFrameSlice<'_>, rect: Rect) -> Option<PatchInspection> {
    let x0 = rect.x.max(0) as u32;
    let y0 = rect.y.max(0) as u32;
    let x1 = (rect.x.saturating_add(rect.width as i32)).max(0) as u32;
    let y1 = (rect.y.saturating_add(rect.height as i32)).max(0) as u32;
    let x1 = x1.min(frame.width);
    let y1 = y1.min(frame.height);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }

    let bpp = frame.format.bytes_per_pixel();
    let mut luma_sum = 0u64;
    let mut min_luma = u8::MAX;
    let mut max_luma = 0u8;
    let mut samples = 0u64;
    let mut edges = 0u64;
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;

    for y in y0..y1 {
        let row = frame.row(y);
        let row_below = if y + 1 < y1 {
            Some(frame.row(y + 1))
        } else {
            None
        };
        for x in x0..x1 {
            let off = (x as usize) * bpp;
            let px = &row[off..off + 4];
            let luma = frame.format.luma_at(px);
            luma_sum += luma as u64;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);

            let (r, g, b) = match frame.format {
                crate::frame::PixelFormat::Bgra8 | crate::frame::PixelFormat::Bgrx8 => {
                    (px[2], px[1], px[0])
                }
                crate::frame::PixelFormat::Rgba8 | crate::frame::PixelFormat::Rgbx8 => {
                    (px[0], px[1], px[2])
                }
            };
            r_sum += r as u64;
            g_sum += g as u64;
            b_sum += b as u64;

            if x + 1 < x1 {
                let r_luma = frame.format.luma_at(&row[off + 4..off + 8]);
                if luma.abs_diff(r_luma) >= 18 {
                    edges += 1;
                }
            }
            if let Some(rb) = row_below {
                let d_luma = frame.format.luma_at(&rb[off..off + 4]);
                if luma.abs_diff(d_luma) >= 18 {
                    edges += 1;
                }
            }
            samples += 1;
        }
    }

    let mean_luma = luma_sum as f32 / samples.max(1) as f32;
    let edge_density = edges as f32 / (samples.max(1) * 2) as f32;
    let non_uniform_ratio = (max_luma.saturating_sub(min_luma)) as f32 / 255.0;

    Some(PatchInspection {
        rect: Rect::new(x0 as i32, y0 as i32, x1 - x0, y1 - y0),
        mean_luma,
        min_luma,
        max_luma,
        edge_density,
        dominant_rgba: [
            (r_sum / samples.max(1)) as u8,
            (g_sum / samples.max(1)) as u8,
            (b_sum / samples.max(1)) as u8,
            255,
        ],
        non_uniform_ratio,
    })
}

/// Measure structural edge density inside an existing bounding box (for AT-SPI2 cross-validation).
///
/// Requires genuine edge density rather than raw `max-min` spread so a single stray bright pixel
/// cannot promote an empty rectangle to `hybrid(semantic+byte)`.
pub fn region_edge_score(frame: &LinearFrameSlice<'_>, rect: Rect) -> f32 {
    inspect_patch(frame, rect)
        .map(|p| {
            if p.edge_density < 0.02 {
                0.0
            } else {
                (p.edge_density * 2.5 + p.non_uniform_ratio * 0.15).min(1.0)
            }
        })
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{OwnedLinearFrame, PixelFormat};

    #[test]
    fn extracts_synthetic_button_box_from_raw_bytes() {
        let width = 160u32;
        let height = 128u32;
        let stride = width * 4;
        let mut frame = OwnedLinearFrame {
            data: [20, 20, 28, 255].repeat((width * height) as usize),
            width,
            height,
            stride,
            format: PixelFormat::Bgra8,
            scale_factor: 1.0,
        };

        // Draw a bright contrasting rectangle (button) at (32, 32, 64, 32)
        for y in 32..64 {
            for x in 32..96 {
                let off = (y * stride + x * 4) as usize;
                let border = !(34..94).contains(&x) || !(34..62).contains(&y);
                let val = if border { 245 } else { 90 };
                frame.data[off] = val;
                frame.data[off + 1] = val;
                frame.data[off + 2] = 200;
            }
        }

        let slice = frame.as_slice();
        let boxes = extract_visual_boxes(&slice, None, 16);
        assert!(!boxes.is_empty());
        let b = boxes[0].rect;
        assert!(b.x <= 32 && b.x + b.width as i32 >= 96);
        assert!(b.y <= 32 && b.y + b.height as i32 >= 64);

        let patch = inspect_patch(&slice, Rect::new(32, 32, 64, 32)).unwrap();
        assert!(patch.edge_density > 0.0);

        // Single stray bright pixel inside an otherwise uniform background must score 0.0
        let mut flat = OwnedLinearFrame {
            data: [24, 24, 24, 255].repeat(64 * 64),
            width: 64,
            height: 64,
            stride: 64 * 4,
            format: PixelFormat::Bgra8,
            scale_factor: 1.0,
        };
        flat.data[100 * 4] = 255;
        flat.data[100 * 4 + 1] = 255;
        flat.data[100 * 4 + 2] = 255;
        assert_eq!(
            region_edge_score(&flat.as_slice(), Rect::new(0, 0, 64, 64)),
            0.0
        );
        assert!(patch.edge_density > 0.01);
        assert!(patch.max_luma > 200);
    }
}
