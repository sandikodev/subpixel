use memmap2::MmapMut;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::os::fd::AsFd;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use subpixel_core::delta::compute_frame_stats;
use subpixel_core::{FrameByteStats, FrameSource, OwnedLinearFrame, PixelFormat, Rect, TileHasher};
use wayland_client::protocol::{
    wl_buffer, wl_output, wl_registry,
    wl_shm::{self, Format as ShmFormat},
    wl_shm_pool,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

#[derive(Debug, Clone, Serialize)]
pub struct GlobalInfo {
    pub name: u32,
    pub interface: String,
    pub version: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TargetProtocolSupport {
    pub ext_image_copy_capture_manager_v1: Option<u32>,
    pub ext_output_image_capture_source_manager_v1: Option<u32>,
    pub zwlr_screencopy_manager_v1: Option<u32>,
    pub zwlr_export_dmabuf_manager_v1: Option<u32>,
    pub ext_foreign_toplevel_list_v1: Option<u32>,
    pub zwlr_foreign_toplevel_manager_v1: Option<u32>,
    pub zwlr_virtual_pointer_manager_v1: Option<u32>,
    pub zwp_virtual_keyboard_manager_v1: Option<u32>,
    pub zwlr_layer_shell_v1: Option<u32>,
    pub zwp_linux_dmabuf_v1: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gate0BenchReport {
    pub iterations: usize,
    pub tile_size: u32,
    pub grid_dimensions: [u32; 2],
    pub total_tiles: usize,
    pub min_ms: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub passes_under_2ms_median: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gate0ProbeReport {
    pub wayland_display: String,
    pub total_globals: usize,
    pub target_protocols: TargetProtocolSupport,
    pub globals: Vec<GlobalInfo>,
    pub frame_stats: FrameByteStats,
    pub tile_hash_benchmark: Gate0BenchReport,
}

#[derive(Default)]
struct RegistryProbeState {
    globals: Vec<GlobalInfo>,
    outputs: Vec<(u32, u32)>,
    shm: Option<(u32, u32)>,
    screencopy: Option<(u32, u32)>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for RegistryProbeState {
    fn event(
        state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "wl_output" {
                state.outputs.push((name, version));
            } else if interface == "wl_shm" {
                state.shm = Some((name, version));
            } else if interface == "zwlr_screencopy_manager_v1" {
                state.screencopy = Some((name, version));
            }
            state.globals.push(GlobalInfo {
                name,
                interface,
                version,
            });
        }
    }
}

struct CaptureState {
    shm: wl_shm::WlShm,
    buffer_info: Option<(ShmFormat, u32, u32, u32)>,
    damage_rects: Vec<Rect>,
    flags: u32,
    done: bool,
    failed: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for CaptureState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, ()> for CaptureState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_output::WlOutput,
        _event: wl_output::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for CaptureState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm::WlShm,
        _event: wl_shm::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for CaptureState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm_pool::WlShmPool,
        _event: wl_shm_pool::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for CaptureState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_buffer::WlBuffer,
        _event: wl_buffer::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for CaptureState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrScreencopyManagerV1,
        _event: <ZwlrScreencopyManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for CaptureState {
    fn event(
        state: &mut Self,
        _proxy: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer {
                format: WEnum::Value(fmt),
                width,
                height,
                stride,
            } => {
                // Prefer 8-bit linear XRGB/ARGB/XBGR/ABGR formats
                if matches!(
                    fmt,
                    ShmFormat::Xrgb8888
                        | ShmFormat::Argb8888
                        | ShmFormat::Xbgr8888
                        | ShmFormat::Abgr8888
                ) || state.buffer_info.is_none()
                {
                    state.buffer_info = Some((fmt, width, height, stride));
                }
            }
            zwlr_screencopy_frame_v1::Event::Flags {
                flags: WEnum::Value(f),
            } => {
                state.flags = f.bits();
            }
            zwlr_screencopy_frame_v1::Event::Damage {
                x,
                y,
                width,
                height,
            } => {
                if width > 0 && height > 0 {
                    state
                        .damage_rects
                        .push(Rect::new(x as i32, y as i32, width, height));
                }
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => {
                state.done = true;
            }
            zwlr_screencopy_frame_v1::Event::Failed => {
                state.failed = true;
            }
            _ => {}
        }
    }
}

fn find_version(globals: &[GlobalInfo], iface: &str) -> Option<u32> {
    globals
        .iter()
        .find(|g| g.interface == iface)
        .map(|g| g.version)
}

pub fn probe_wayland_globals() -> Result<(Vec<GlobalInfo>, TargetProtocolSupport), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("Wayland connect failed: {e}"))?;
    let display = conn.display();
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _reg = display.get_registry(&qh, ());

    let mut state = RegistryProbeState::default();
    queue
        .roundtrip(&mut state)
        .map_err(|e| format!("Wayland roundtrip failed: {e}"))?;

    let support = TargetProtocolSupport {
        ext_image_copy_capture_manager_v1: find_version(
            &state.globals,
            "ext_image_copy_capture_manager_v1",
        ),
        ext_output_image_capture_source_manager_v1: find_version(
            &state.globals,
            "ext_output_image_capture_source_manager_v1",
        ),
        zwlr_screencopy_manager_v1: find_version(&state.globals, "zwlr_screencopy_manager_v1"),
        zwlr_export_dmabuf_manager_v1: find_version(
            &state.globals,
            "zwlr_export_dmabuf_manager_v1",
        ),
        ext_foreign_toplevel_list_v1: find_version(&state.globals, "ext_foreign_toplevel_list_v1"),
        zwlr_foreign_toplevel_manager_v1: find_version(
            &state.globals,
            "zwlr_foreign_toplevel_manager_v1",
        ),
        zwlr_virtual_pointer_manager_v1: find_version(
            &state.globals,
            "zwlr_virtual_pointer_manager_v1",
        ),
        zwp_virtual_keyboard_manager_v1: find_version(
            &state.globals,
            "zwp_virtual_keyboard_manager_v1",
        ),
        zwlr_layer_shell_v1: find_version(&state.globals, "zwlr_layer_shell_v1"),
        zwp_linux_dmabuf_v1: find_version(&state.globals, "zwp_linux_dmabuf_v1"),
    };

    Ok((state.globals, support))
}

pub(crate) fn create_shm_backing(size: usize) -> Result<(fs::File, MmapMut), String> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = format!(
        "{runtime_dir}/subpixel-shm-{}-{nonce}.bin",
        std::process::id()
    );

    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("Failed to create shm backing file {path}: {e}"))?;
    let _ = fs::remove_file(&path);
    file.set_len(size as u64)
        .map_err(|e| format!("Failed to size shm backing file: {e}"))?;

    // SAFETY: The backing file is unlinked and owned exclusively by this process,
    // sized explicitly to `size` bytes, and unmapped before the file closes.
    let mmap = unsafe { MmapMut::map_mut(&file) }
        .map_err(|e| format!("Failed to mmap shm backing file: {e}"))?;
    Ok((file, mmap))
}

pub fn capture_wl_shm_frame() -> Result<OwnedLinearFrame, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("Wayland connect failed: {e}"))?;
    let display = conn.display();

    let mut probe_queue = conn.new_event_queue::<RegistryProbeState>();
    let probe_qh = probe_queue.handle();
    let _probe_reg = display.get_registry(&probe_qh, ());
    let mut probe = RegistryProbeState::default();
    probe_queue
        .roundtrip(&mut probe)
        .map_err(|e| format!("Registry roundtrip failed: {e}"))?;

    let (shm_name, shm_ver) = probe
        .shm
        .ok_or_else(|| "wl_shm global not advertised".to_string())?;
    let (sc_name, sc_ver) = probe
        .screencopy
        .ok_or_else(|| "zwlr_screencopy_manager_v1 not advertised".to_string())?;
    let (out_name, out_ver) = *probe
        .outputs
        .first()
        .ok_or_else(|| "No wl_output advertised".to_string())?;

    let mut queue = conn.new_event_queue::<CaptureState>();
    let qh = queue.handle();
    let reg = display.get_registry(&qh, ());

    let shm: wl_shm::WlShm = reg.bind(shm_name, shm_ver.min(1), &qh, ());
    let screencopy: ZwlrScreencopyManagerV1 = reg.bind(sc_name, sc_ver.min(3), &qh, ());
    let output: wl_output::WlOutput = reg.bind(out_name, out_ver.min(4), &qh, ());

    let mut state = CaptureState {
        shm,
        buffer_info: None,
        damage_rects: Vec::new(),
        flags: 0,
        done: false,
        failed: false,
    };

    let frame = screencopy.capture_output(0, &output, &qh, ());
    queue
        .roundtrip(&mut state)
        .map_err(|e| format!("Screencopy buffer negotiation roundtrip failed: {e}"))?;

    let (shm_fmt, width, height, stride) = state
        .buffer_info
        .ok_or_else(|| "Compositor did not advertise a supported wl_shm buffer".to_string())?;

    // Wayland 32-bit wl_shm formats are little-endian packed u32 on x86_64/aarch64:
    // Xrgb8888 -> [B, G, R, X], Xbgr8888 -> [R, G, B, X], etc.
    let pixel_format = match shm_fmt {
        ShmFormat::Argb8888 => PixelFormat::Bgra8,
        ShmFormat::Xrgb8888 => PixelFormat::Bgrx8,
        ShmFormat::Abgr8888 => PixelFormat::Rgba8,
        ShmFormat::Xbgr8888 => PixelFormat::Rgbx8,
        _ => {
            return Err(format!(
                "Unsupported wl_shm format for Gate 0 PoC: {shm_fmt:?}"
            ));
        }
    };

    let byte_size = (stride as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "Buffer size overflow".to_string())?;
    let (file, mmap) = create_shm_backing(byte_size)?;

    let pool = state
        .shm
        .create_pool(file.as_fd(), byte_size as i32, &qh, ());
    let wl_buf = pool.create_buffer(
        0,
        width as i32,
        height as i32,
        stride as i32,
        shm_fmt,
        &qh,
        (),
    );

    frame.copy(&wl_buf);
    while !state.done && !state.failed {
        queue
            .blocking_dispatch(&mut state)
            .map_err(|e| format!("Wayland dispatch failed during frame copy: {e}"))?;
    }

    if state.failed {
        return Err("zwlr_screencopy_frame_v1 reported Failed".to_string());
    }

    // Handle Y-inverted buffers if compositor sets flags bit 0
    let mut data = vec![0u8; byte_size];
    let y_invert = (state.flags & 1) != 0;
    if y_invert {
        let row_len = stride as usize;
        for y in 0..height as usize {
            let src_y = height as usize - 1 - y;
            let src_off = src_y * row_len;
            let dst_off = y * row_len;
            data[dst_off..dst_off + row_len].copy_from_slice(&mmap[src_off..src_off + row_len]);
        }
    } else {
        data.copy_from_slice(&mmap[..byte_size]);
    }

    wl_buf.destroy();
    pool.destroy();
    frame.destroy();

    Ok(OwnedLinearFrame {
        data,
        width,
        height,
        stride,
        format: pixel_format,
        scale_factor: 1.0,
    })
}

pub fn run_gate0_probe(bench_iterations: usize) -> Result<Gate0ProbeReport, String> {
    let wayland_display =
        std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "<unknown>".to_string());
    let (globals, target_protocols) = probe_wayland_globals()?;
    let frame = capture_wl_shm_frame()?;
    let slice = frame.as_slice();
    let frame_stats = compute_frame_stats(&slice, 4);

    let mut hasher = TileHasher::with_default_tile(frame.width, frame.height);
    let grid = hasher.grid_dimensions();
    let total_tiles = hasher.total_tiles();

    // Warmup
    let mut sink = 0u64;
    for _ in 0..3 {
        sink ^= hasher.hash_all_tiles_stateless(&slice);
    }

    let mut timings_ms = Vec::with_capacity(bench_iterations);
    for _ in 0..bench_iterations {
        let t0 = Instant::now();
        sink ^= hasher.hash_all_tiles_stateless(&slice);
        let dt = t0.elapsed().as_secs_f64() * 1000.0;
        timings_ms.push(dt);
    }
    std::hint::black_box(sink);

    timings_ms.sort_by(|a, b| a.total_cmp(b));
    let min_ms = *timings_ms.first().unwrap_or(&0.0);
    let max_ms = *timings_ms.last().unwrap_or(&0.0);
    let median_ms = timings_ms[timings_ms.len() / 2];
    let p95_idx = ((timings_ms.len() as f64) * 0.95).ceil() as usize;
    let p95_ms = timings_ms[p95_idx.min(timings_ms.len().saturating_sub(1))];

    Ok(Gate0ProbeReport {
        wayland_display,
        total_globals: globals.len(),
        target_protocols,
        globals,
        frame_stats,
        tile_hash_benchmark: Gate0BenchReport {
            iterations: bench_iterations,
            tile_size: subpixel_core::delta::DEFAULT_TILE_SIZE,
            grid_dimensions: [grid.0, grid.1],
            total_tiles,
            min_ms,
            median_ms,
            p95_ms,
            max_ms,
            passes_under_2ms_median: median_ms < 2.0,
        },
    })
}

struct ShmBufferCache {
    _file: fs::File,
    mmap: MmapMut,
    pool: wl_shm_pool::WlShmPool,
    wl_buf: wl_buffer::WlBuffer,
    format: ShmFormat,
    width: u32,
    height: u32,
    stride: u32,
    byte_size: usize,
}

impl Drop for ShmBufferCache {
    fn drop(&mut self) {
        self.wl_buf.destroy();
        self.pool.destroy();
    }
}

/// Persistent Wayland `zwlr_screencopy_manager_v1` `FrameSource` using a reusable linear `wl_shm` pool.
pub struct WaylandScreencopyFrameSource {
    conn: Connection,
    queue: wayland_client::EventQueue<CaptureState>,
    screencopy: ZwlrScreencopyManagerV1,
    screencopy_version: u32,
    output: wl_output::WlOutput,
    state: CaptureState,
    shm_cache: Option<ShmBufferCache>,
    scale_factor: f32,
}

// SAFETY: Access is synchronized behind `&mut self` in `FrameSource::capture_linear_frame`.
unsafe impl Send for WaylandScreencopyFrameSource {}

impl WaylandScreencopyFrameSource {
    pub fn connect(scale_factor: f32) -> Result<Self, String> {
        let conn =
            Connection::connect_to_env().map_err(|e| format!("Wayland connect failed: {e}"))?;
        let display = conn.display();

        let mut probe_queue = conn.new_event_queue::<RegistryProbeState>();
        let probe_qh = probe_queue.handle();
        let _probe_reg = display.get_registry(&probe_qh, ());
        let mut probe = RegistryProbeState::default();
        probe_queue
            .roundtrip(&mut probe)
            .map_err(|e| format!("Registry roundtrip failed: {e}"))?;

        let (shm_name, shm_ver) = probe
            .shm
            .ok_or_else(|| "wl_shm global not advertised".to_string())?;
        let (sc_name, sc_ver) = probe
            .screencopy
            .ok_or_else(|| "zwlr_screencopy_manager_v1 not advertised".to_string())?;
        let (out_name, out_ver) = *probe
            .outputs
            .first()
            .ok_or_else(|| "No wl_output advertised".to_string())?;

        let mut queue = conn.new_event_queue::<CaptureState>();
        let qh = queue.handle();
        let reg = display.get_registry(&qh, ());

        let screencopy_version = sc_ver.min(3);
        let shm: wl_shm::WlShm = reg.bind(shm_name, shm_ver.min(1), &qh, ());
        let screencopy: ZwlrScreencopyManagerV1 = reg.bind(sc_name, screencopy_version, &qh, ());
        let output: wl_output::WlOutput = reg.bind(out_name, out_ver.min(4), &qh, ());

        let mut state = CaptureState {
            shm,
            buffer_info: None,
            damage_rects: Vec::new(),
            flags: 0,
            done: false,
            failed: false,
        };
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Initial screencopy bind roundtrip failed: {e}"))?;

        Ok(Self {
            conn,
            queue,
            screencopy,
            screencopy_version,
            output,
            state,
            shm_cache: None,
            scale_factor: if scale_factor > 0.0 {
                scale_factor
            } else {
                1.0
            },
        })
    }

    pub fn set_scale_factor(&mut self, scale: f32) {
        if scale > 0.0 {
            self.scale_factor = scale;
        }
    }
}

impl FrameSource for WaylandScreencopyFrameSource {
    fn backend_name(&self) -> &'static str {
        "wlr-screencopy(wl_shm)"
    }

    fn capture_linear_frame(&mut self) -> Result<(OwnedLinearFrame, Vec<Rect>), String> {
        let qh = self.queue.handle();
        self.state.buffer_info = None;
        self.state.damage_rects.clear();
        self.state.flags = 0;
        self.state.done = false;
        self.state.failed = false;

        let frame = self.screencopy.capture_output(0, &self.output, &qh, ());
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|e| format!("Screencopy negotiation failed: {e}"))?;

        let (shm_fmt, width, height, stride) = self
            .state
            .buffer_info
            .ok_or_else(|| "No supported wl_shm format advertised".to_string())?;

        let pixel_format = match shm_fmt {
            ShmFormat::Argb8888 => PixelFormat::Bgra8,
            ShmFormat::Xrgb8888 => PixelFormat::Bgrx8,
            ShmFormat::Abgr8888 => PixelFormat::Rgba8,
            ShmFormat::Xbgr8888 => PixelFormat::Rgbx8,
            _ => return Err(format!("Unsupported wl_shm format: {shm_fmt:?}")),
        };

        let byte_size = (stride as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| "Buffer size overflow".to_string())?;

        let had_cache = self.shm_cache.as_ref().is_some_and(|c| {
            c.format == shm_fmt
                && c.width == width
                && c.height == height
                && c.stride == stride
                && c.byte_size == byte_size
        });

        if !had_cache {
            self.shm_cache = None;
            let (file, mmap) = create_shm_backing(byte_size)?;
            let pool = self
                .state
                .shm
                .create_pool(file.as_fd(), byte_size as i32, &qh, ());
            let wl_buf = pool.create_buffer(
                0,
                width as i32,
                height as i32,
                stride as i32,
                shm_fmt,
                &qh,
                (),
            );
            self.shm_cache = Some(ShmBufferCache {
                _file: file,
                mmap,
                pool,
                wl_buf,
                format: shm_fmt,
                width,
                height,
                stride,
                byte_size,
            });
        }

        let cache = self.shm_cache.as_ref().expect("shm cache initialized");
        if had_cache && self.screencopy_version >= 2 {
            frame.copy_with_damage(&cache.wl_buf);
        } else {
            frame.copy(&cache.wl_buf);
        }

        while !self.state.done && !self.state.failed {
            self.queue
                .blocking_dispatch(&mut self.state)
                .map_err(|e| format!("Screencopy dispatch failed: {e}"))?;
        }
        let _ = self.conn.flush();

        if self.state.failed {
            frame.destroy();
            return Err("zwlr_screencopy_frame_v1 reported Failed".to_string());
        }

        let mut data = vec![0u8; byte_size];
        let y_invert = (self.state.flags & 1) != 0;
        let mmap = &self.shm_cache.as_ref().expect("shm cache alive").mmap;
        if y_invert {
            let row_len = stride as usize;
            for y in 0..height as usize {
                let src_y = height as usize - 1 - y;
                let src_off = src_y * row_len;
                let dst_off = y * row_len;
                data[dst_off..dst_off + row_len].copy_from_slice(&mmap[src_off..src_off + row_len]);
            }
        } else {
            data.copy_from_slice(&mmap[..byte_size]);
        }

        let damage_rects = std::mem::take(&mut self.state.damage_rects);
        frame.destroy();

        Ok((
            OwnedLinearFrame {
                data,
                width,
                height,
                stride,
                format: pixel_format,
                scale_factor: self.scale_factor,
            },
            damage_rects,
        ))
    }
}
