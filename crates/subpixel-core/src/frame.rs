use serde::{Deserialize, Serialize};

/// Pixel memory layout of a linear CPU-accessible frame buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelFormat {
    Bgra8,
    Bgrx8,
    Rgba8,
    Rgbx8,
}

impl PixelFormat {
    #[inline]
    pub const fn bytes_per_pixel(self) -> usize {
        4
    }

    /// Approximate perceptual luma Y in 0..=255 using integer weights (R + 2G + B) >> 2.
    #[inline]
    pub fn luma_at(self, px: &[u8]) -> u8 {
        debug_assert!(px.len() >= 4);
        let (r, g, b) = match self {
            Self::Bgra8 | Self::Bgrx8 => (px[2] as u16, px[1] as u16, px[0] as u16),
            Self::Rgba8 | Self::Rgbx8 => (px[0] as u16, px[1] as u16, px[2] as u16),
        };
        ((r + (g << 1) + b) >> 2) as u8
    }
}

/// Axis-aligned rectangle in pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    #[inline]
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[inline]
    pub const fn area(self) -> u64 {
        self.width as u64 * self.height as u64
    }
}

/// Borrowed view over a row-major linear framebuffer slice.
#[derive(Debug, Clone, Copy)]
pub struct LinearFrameSlice<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: PixelFormat,
    pub scale_factor: f32,
}

impl<'a> LinearFrameSlice<'a> {
    pub fn new(
        data: &'a [u8],
        width: u32,
        height: u32,
        stride: u32,
        format: PixelFormat,
        scale_factor: f32,
    ) -> Result<Self, &'static str> {
        let min_stride = width
            .checked_mul(format.bytes_per_pixel() as u32)
            .ok_or("frame width overflow")?;
        if stride < min_stride {
            return Err("stride smaller than width * bytes_per_pixel");
        }
        let needed = (stride as usize)
            .checked_mul(height as usize)
            .ok_or("frame byte size overflow")?;
        if data.len() < needed {
            return Err("frame slice smaller than stride * height");
        }
        Ok(Self {
            data,
            width,
            height,
            stride,
            format,
            scale_factor,
        })
    }

    #[inline]
    pub fn row(&self, y: u32) -> &[u8] {
        let start = y as usize * self.stride as usize;
        let row_bytes = self.width as usize * self.format.bytes_per_pixel();
        &self.data[start..start + row_bytes]
    }
}

/// Owned linear frame buffer for tests, synthetic damage, and cross-thread handoff.
#[derive(Debug, Clone)]
pub struct OwnedLinearFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: PixelFormat,
    pub scale_factor: f32,
}

impl OwnedLinearFrame {
    pub fn as_slice(&self) -> LinearFrameSlice<'_> {
        LinearFrameSlice {
            data: &self.data,
            width: self.width,
            height: self.height,
            stride: self.stride,
            format: self.format,
            scale_factor: self.scale_factor,
        }
    }
}
