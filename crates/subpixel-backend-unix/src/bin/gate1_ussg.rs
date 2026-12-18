use serde::Serialize;
use std::time::Instant;
use subpixel_backend_unix::probe_unix_platform;
use subpixel_core::{TileHasher, build_ussg, extract_visual_boxes};

#[derive(Serialize)]
struct Gate1Report {
    manifest: subpixel_core::CapabilityManifest,
    timings_ms: serde_json::Value,
    payload_bytes: usize,
    ussg: subpixel_core::ScreenSceneGraph,
}

fn main() {
    let t_total = Instant::now();
    let mut bundle = match probe_unix_platform() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("probe_unix_platform failed: {e}");
            std::process::exit(1);
        }
    };

    let t_cap = Instant::now();
    let (frame, _) = bundle
        .frame_source
        .capture_linear_frame()
        .expect("capture_linear_frame failed");
    let capture_ms = t_cap.elapsed().as_secs_f64() * 1000.0;

    let slice = frame.as_slice();

    let t_delta = Instant::now();
    let mut hasher = TileHasher::with_default_tile(frame.width, frame.height);
    let dirty = hasher.diff_frame(&slice);
    let delta_ms = t_delta.elapsed().as_secs_f64() * 1000.0;

    let t_seg = Instant::now();
    let boxes = extract_visual_boxes(&slice, Some(&dirty), 24);
    let segment_ms = t_seg.elapsed().as_secs_f64() * 1000.0;

    let t_win = Instant::now();
    let windows = bundle
        .window_source
        .as_mut()
        .and_then(|w| w.list_windows().ok());
    let window_ms = t_win.elapsed().as_secs_f64() * 1000.0;

    let app_hint = windows
        .as_ref()
        .and_then(|ws| ws.iter().find(|w| w.focused && !w.is_overlay))
        .and_then(|w| w.app_id.clone().or_else(|| w.title.clone()));

    let t_sem = Instant::now();
    let semantic = bundle
        .semantic_source
        .as_mut()
        .and_then(|s| s.query_nodes_focused(app_hint.as_deref()).ok());
    let semantic_ms = t_sem.elapsed().as_secs_f64() * 1000.0;

    let ussg = build_ussg(
        1,
        &bundle.output_name,
        &slice,
        windows.as_deref(),
        semantic.as_deref(),
        &boxes,
        48,
    );
    let ussg_json = serde_json::to_string(&ussg).expect("USSG serialize");
    let payload_bytes = ussg_json.len();
    let total_ms = t_total.elapsed().as_secs_f64() * 1000.0;

    let report = Gate1Report {
        manifest: bundle.manifest,
        timings_ms: serde_json::json!({
            "capture_ms": capture_ms,
            "delta_ms": delta_ms,
            "segment_ms": segment_ms,
            "window_ms": window_ms,
            "semantic_ms": semantic_ms,
            "grounding_compute_ms": delta_ms + segment_ms + window_ms + semantic_ms,
            "total_with_probe_ms": total_ms
        }),
        payload_bytes,
        ussg,
    };

    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
