use crate::atspi_tree::AtSpiSemanticSource;
use crate::hypr_tree::HyprlandIpcWindowTree;
use crate::sway_tree::SwayIpcWindowTree;
use crate::wayland_input::WaylandVirtualInputSink;
use crate::wayland_probe::{WaylandScreencopyFrameSource, probe_wayland_globals};
use crate::wayland_toplevel::WlrForeignToplevelWindowTree;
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

fn push_probe(
    report: &mut Vec<ProbeEntry>,
    axis: &str,
    candidate: &str,
    available: bool,
    reason: impl Into<String>,
) {
    report.push(ProbeEntry {
        axis: axis.into(),
        candidate: candidate.into(),
        available,
        reason: reason.into(),
    });
}

/// Zero-config runtime capability probe across all 4 PAL axes.
///
/// Environment overrides (useful for testing degradation or forcing a specific backend):
/// - `SUBPIXEL_WINDOW_BACKEND`: `auto` (default) | `none` | `swayipc` | `hyprland` | `wlr-foreign-toplevel`
/// - `SUBPIXEL_SEMANTIC_BACKEND`: `auto` (default) | `none` | `at-spi2`
pub fn probe_unix_platform() -> Result<UnixBackendBundle, String> {
    let mut probe_report = Vec::new();
    let win_override = env::var("SUBPIXEL_WINDOW_BACKEND").ok();
    let win_mode = win_override.as_deref().unwrap_or("auto");

    let mut display_scale: f32 = 1.0;
    let mut output_name = "WL-1".to_string();
    let mut logical_bounds_hint: Option<Rect> = None;
    let mut window_source: Option<Box<dyn WindowTreeSource>> = None;

    if win_mode == "none" {
        push_probe(
            &mut probe_report,
            "window_tree",
            "none",
            false,
            "Disabled by SUBPIXEL_WINDOW_BACKEND=none",
        );
    } else {
        if win_mode == "auto" || win_mode == "swayipc" {
            match SwayIpcWindowTree::connect_auto() {
                Ok(sw) => {
                    if let Ok(out) = sw.active_output() {
                        output_name = out.name;
                        display_scale = out.scale.unwrap_or(1.0);
                        logical_bounds_hint = Some(Rect::new(
                            out.rect.x,
                            out.rect.y,
                            out.rect.width,
                            out.rect.height,
                        ));
                    }
                    push_probe(
                        &mut probe_report,
                        "window_tree",
                        "swayipc",
                        true,
                        format!("Connected; scale={display_scale}"),
                    );
                    window_source = Some(Box::new(sw));
                }
                Err(e) => push_probe(&mut probe_report, "window_tree", "swayipc", false, e),
            }
        }

        if window_source.is_none() && (win_mode == "auto" || win_mode == "hyprland") {
            match HyprlandIpcWindowTree::connect_auto() {
                Ok(hy) => {
                    if let Ok(mon) = hy.active_monitor() {
                        output_name = mon.name;
                        display_scale = mon.scale.max(0.1);
                        logical_bounds_hint = Some(Rect::new(
                            mon.x,
                            mon.y,
                            ((mon.width as f32) / display_scale).round() as u32,
                            ((mon.height as f32) / display_scale).round() as u32,
                        ));
                    }
                    push_probe(
                        &mut probe_report,
                        "window_tree",
                        "hyprland-ipc",
                        true,
                        format!("Connected; scale={display_scale}"),
                    );
                    window_source = Some(Box::new(hy));
                }
                Err(e) => push_probe(&mut probe_report, "window_tree", "hyprland-ipc", false, e),
            }
        }
    }

    // Wayland globals inspection
    let (_, support) = probe_wayland_globals()?;
    push_probe(
        &mut probe_report,
        "frame",
        "ext_image_copy_capture_manager_v1",
        support.ext_image_copy_capture_manager_v1.is_some(),
        support
            .ext_image_copy_capture_manager_v1
            .map(|v| format!("advertised v{v}"))
            .unwrap_or_else(|| "not advertised".into()),
    );

    // Axis 1: Mandatory FrameSource
    let mut frame_source = WaylandScreencopyFrameSource::connect(display_scale)?;
    push_probe(
        &mut probe_report,
        "frame",
        "zwlr_screencopy_manager_v1",
        true,
        "active linear wl_shm source",
    );

    // Only run an initial probe capture when no compositor IPC gave us logical output bounds.
    let logical_bounds = match logical_bounds_hint {
        Some(b) => b,
        None => {
            let (sample_frame, _) = frame_source.capture_linear_frame()?;
            Rect::new(
                0,
                0,
                ((sample_frame.width as f32) / display_scale).round() as u32,
                ((sample_frame.height as f32) / display_scale).round() as u32,
            )
        }
    };

    // Generic wlroots foreign-toplevel fallback (covers Labwc, River, Wayfire, etc.)
    if window_source.is_none()
        && win_mode != "none"
        && (win_mode == "auto" || win_mode == "wlr-foreign-toplevel")
    {
        match WlrForeignToplevelWindowTree::connect(logical_bounds) {
            Ok(wlr) => {
                push_probe(
                    &mut probe_report,
                    "window_tree",
                    "wlr-foreign-toplevel",
                    true,
                    "Connected via zwlr_foreign_toplevel_manager_v1",
                );
                window_source = Some(Box::new(wlr));
            }
            Err(e) => push_probe(
                &mut probe_report,
                "window_tree",
                "wlr-foreign-toplevel",
                false,
                e,
            ),
        }
    }

    // Axis 2: Mandatory InputSink
    let input_sink = WaylandVirtualInputSink::connect(logical_bounds.width, logical_bounds.height)?;
    push_probe(
        &mut probe_report,
        "input",
        "wlr-virtual-pointer+keyboard",
        true,
        format!(
            "bound virtual input ({}x{} logical)",
            logical_bounds.width, logical_bounds.height
        ),
    );

    // Axis 4: Optional SemanticTreeSource
    let sem_override = env::var("SUBPIXEL_SEMANTIC_BACKEND").ok();
    let semantic_source: Option<Box<dyn SemanticTreeSource>> =
        if sem_override.as_deref() == Some("none") {
            push_probe(
                &mut probe_report,
                "semantic_tree",
                "at-spi2",
                false,
                "Disabled by SUBPIXEL_SEMANTIC_BACKEND=none",
            );
            None
        } else {
            match AtSpiSemanticSource::connect_auto() {
                Ok(sem) => {
                    push_probe(
                        &mut probe_report,
                        "semantic_tree",
                        "at-spi2",
                        true,
                        "Connected to org.a11y.Bus",
                    );
                    Some(Box::new(sem))
                }
                Err(e) => {
                    push_probe(&mut probe_report, "semantic_tree", "at-spi2", false, e);
                    None
                }
            }
        };

    let level = match (&window_source, &semantic_source) {
        (Some(_), Some(_)) => CapabilityLevel::Full,
        (Some(_), None) | (None, Some(_)) => CapabilityLevel::VisualAndWindow,
        (None, None) => CapabilityLevel::MinimalByteOnly,
    };

    let manifest = CapabilityManifest {
        level,
        frame_backend: frame_source.backend_name().to_string(),
        input_backend: input_sink.backend_name().to_string(),
        window_tree_backend: window_source.as_ref().map(|w| w.backend_name().to_string()),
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
