use crate::atspi_tree::AtSpiSemanticSource;
use crate::sway_tree::SwayIpcWindowTree;
use crate::wayland_input::WaylandVirtualInputSink;
use crate::wayland_probe::{WaylandScreencopyFrameSource, probe_wayland_globals};
use std::env;
use subpixel_core::{
    CapabilityLevel, CapabilityManifest, CoordinateSpace, FrameSource, InputSink, ProbeEntry, Rect,
    SemanticTreeSource, WindowTreeSource,
};

pub struct UnixBackendBundle {
    pub manifest: CapabilityManifest,
    pub output_name: String,
    pub logical_bounds: Rect,
    pub frame_source: Box<dyn FrameSource>,
    pub input_sink: Box<dyn InputSink>,
    pub window_source: Option<Box<dyn WindowTreeSource>>,
    pub semantic_source: Option<Box<dyn SemanticTreeSource>>,
}

/// Zero-config runtime capability probe across all 4 PAL axes.
/// Supports `SUBPIXEL_WINDOW_BACKEND=none` and `SUBPIXEL_SEMANTIC_BACKEND=none` overrides for testing graceful degradation.
pub fn probe_unix_platform() -> Result<UnixBackendBundle, String> {
    let mut probe_report = Vec::new();

    // Axis 3 (probed early to extract fractional display scale & logical bounds if SwayIPC is active)
    let win_override = env::var("SUBPIXEL_WINDOW_BACKEND").ok();
    let mut sway_scale: f32 = 1.0;
    let mut output_name = "eDP-1".to_string();
    let mut logical_bounds_hint: Option<Rect> = None;

    let window_source: Option<Box<dyn WindowTreeSource>> = if win_override.as_deref() == Some("none") {
        probe_report.push(ProbeEntry {
            axis: "window_tree".into(),
            candidate: "swayipc".into(),
            available: false,
            reason: "Disabled by SUBPIXEL_WINDOW_BACKEND=none".into(),
        });
        None
    } else {
        match SwayIpcWindowTree::connect_auto() {
            Ok(sw) => {
                if let Ok(out) = sw.active_output() {
                    output_name = out.name;
                    sway_scale = out.scale.unwrap_or(1.0);
                    logical_bounds_hint = Some(Rect::new(
                        out.rect.x,
                        out.rect.y,
                        out.rect.width,
                        out.rect.height,
                    ));
                }
                probe_report.push(ProbeEntry {
                    axis: "window_tree".into(),
                    candidate: "swayipc".into(),
                    available: true,
                    reason: format!("Connected; scale={sway_scale}"),
                });
                Some(Box::new(sw))
            }
            Err(e) => {
                probe_report.push(ProbeEntry {
                    axis: "window_tree".into(),
                    candidate: "swayipc".into(),
                    available: false,
                    reason: e,
                });
                None
            }
        }
    };

    // Wayland globals inspection
    let (_, support) = probe_wayland_globals()?;
    probe_report.push(ProbeEntry {
        axis: "frame".into(),
        candidate: "ext_image_copy_capture_manager_v1".into(),
        available: support.ext_image_copy_capture_manager_v1.is_some(),
        reason: support
            .ext_image_copy_capture_manager_v1
            .map(|v| format!("advertised v{v}"))
            .unwrap_or_else(|| "not advertised".into()),
    });

    // Axis 1: Mandatory FrameSource
    let mut frame_source = WaylandScreencopyFrameSource::connect(sway_scale)?;
    probe_report.push(ProbeEntry {
        axis: "frame".into(),
        candidate: "zwlr_screencopy_manager_v1".into(),
        available: true,
        reason: "active linear wl_shm source".into(),
    });

    // Ensure logical_bounds even without SwayIPC
    let (sample_frame, _) = frame_source.capture_linear_frame()?;
    let logical_bounds = logical_bounds_hint.unwrap_or_else(|| {
        Rect::new(
            0,
            0,
            ((sample_frame.width as f32) / sway_scale).round() as u32,
            ((sample_frame.height as f32) / sway_scale).round() as u32,
        )
    });

    // Axis 2: Mandatory InputSink
    let input_sink = WaylandVirtualInputSink::connect(logical_bounds.width, logical_bounds.height)?;
    probe_report.push(ProbeEntry {
        axis: "input".into(),
        candidate: "wlr-virtual-pointer+keyboard".into(),
        available: true,
        reason: format!(
            "bound virtual input ({}x{} logical)",
            logical_bounds.width, logical_bounds.height
        ),
    });

    // Axis 4: Optional SemanticTreeSource
    let sem_override = env::var("SUBPIXEL_SEMANTIC_BACKEND").ok();
    let semantic_source: Option<Box<dyn SemanticTreeSource>> =
        if sem_override.as_deref() == Some("none") {
            probe_report.push(ProbeEntry {
                axis: "semantic_tree".into(),
                candidate: "at-spi2".into(),
                available: false,
                reason: "Disabled by SUBPIXEL_SEMANTIC_BACKEND=none".into(),
            });
            None
        } else {
            match AtSpiSemanticSource::connect_auto() {
                Ok(sem) => {
                    probe_report.push(ProbeEntry {
                        axis: "semantic_tree".into(),
                        candidate: "at-spi2".into(),
                        available: true,
                        reason: "Connected to org.a11y.Bus".into(),
                    });
                    Some(Box::new(sem))
                }
                Err(e) => {
                    probe_report.push(ProbeEntry {
                        axis: "semantic_tree".into(),
                        candidate: "at-spi2".into(),
                        available: false,
                        reason: e,
                    });
                    None
                }
            }
        };

    let level = match (&window_source, &semantic_source) {
        (Some(_), Some(_)) => CapabilityLevel::Full,
        (Some(_), None) => CapabilityLevel::VisualAndWindow,
        (None, _) => CapabilityLevel::MinimalByteOnly,
    };

    let manifest = CapabilityManifest {
        level,
        frame_backend: frame_source.backend_name().to_string(),
        input_backend: input_sink.backend_name().to_string(),
        window_tree_backend: window_source
            .as_ref()
            .map(|w| w.backend_name().to_string()),
        semantic_tree_backend: semantic_source
            .as_ref()
            .map(|s| s.backend_name().to_string()),
        coordinate_space: CoordinateSpace::LogicalOutput,
        probe_report,
    };

    Ok(UnixBackendBundle {
        manifest,
        output_name,
        logical_bounds,
        frame_source: Box::new(frame_source),
        input_sink: Box::new(input_sink),
        window_source,
        semantic_source,
    })
}
