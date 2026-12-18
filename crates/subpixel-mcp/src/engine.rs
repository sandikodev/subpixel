use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use subpixel_backend_unix::{UnixBackendBundle, named_key_to_evdev, probe_unix_platform};
use subpixel_core::{
    ActionVerdict, CandidateActionSpec, DirtyTile, GuardrailConfig, GuardrailEngine,
    GuardrailVerdict, InputEvent, LatentState, OwnedLinearFrame, PointerButton, Rect,
    ScreenSceneGraph, TileHasher, TransitionRecord, WindowInfo, build_ussg, diff_ussg,
    encode_latent_state, evaluate_transition, extract_visual_boxes, inspect_patch,
    predict_next_latent, score_candidate_actions,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryMetrics {
    pub frame_seq: u64,
    pub last_capture_ms: f64,
    pub last_grounding_ms: f64,
    pub last_verify_ms: f64,
    pub last_dirty_tiles: usize,
    pub kill_switch_engaged: bool,
    pub transitions_recorded: u64,
}

pub struct SubpixelEngine {
    bundle: UnixBackendBundle,
    hasher: TileHasher,
    guardrails: GuardrailEngine,
    kill_switch: Arc<AtomicBool>,
    frame_seq: u64,
    last_frame: Option<OwnedLinearFrame>,
    last_dirty: Vec<DirtyTile>,
    last_ussg: Option<ScreenSceneGraph>,
    last_windows: Vec<WindowInfo>,
    last_latent: Option<LatentState>,
    transition_log_path: Option<PathBuf>,
    metrics: TelemetryMetrics,
}

impl SubpixelEngine {
    pub fn init(
        kill_switch: Arc<AtomicBool>,
        transition_log_path: Option<PathBuf>,
    ) -> Result<Self, String> {
        let mut bundle = probe_unix_platform()?;
        let (first_frame, _) = bundle.frame_source.capture_linear_frame()?;
        let mut hasher = TileHasher::with_default_tile(first_frame.width, first_frame.height);
        let dirty = hasher.diff_frame(&first_frame.as_slice());

        let mut engine = Self {
            bundle,
            hasher,
            guardrails: GuardrailEngine::new(GuardrailConfig::default(), Arc::clone(&kill_switch)),
            kill_switch,
            frame_seq: 0,
            last_frame: Some(first_frame),
            last_dirty: dirty,
            last_ussg: None,
            last_windows: Vec::new(),
            last_latent: None,
            transition_log_path,
            metrics: TelemetryMetrics {
                frame_seq: 0,
                last_capture_ms: 0.0,
                last_grounding_ms: 0.0,
                last_verify_ms: 0.0,
                last_dirty_tiles: 0,
                kill_switch_engaged: false,
                transitions_recorded: 0,
            },
        };
        let _ = engine.refresh_observation(true, 48, "focused")?;
        Ok(engine)
    }

    pub fn capability_manifest_json(&self) -> Value {
        serde_json::to_value(&self.bundle.manifest).unwrap_or_else(|_| json!({}))
    }

    pub fn metrics_json(&mut self) -> Value {
        self.metrics.kill_switch_engaged = self.kill_switch.load(Ordering::Relaxed);
        serde_json::to_value(&self.metrics).unwrap_or_else(|_| json!({}))
    }

    pub fn tool_screen_capabilities(&mut self) -> Result<Value, String> {
        Ok(json!({
            "output_name": self.bundle.output_name,
            "logical_bounds": self.bundle.logical_bounds,
            "manifest": self.bundle.manifest,
            "metrics": self.metrics_json(),
        }))
    }

    pub fn current_scene_json(&self) -> Value {
        serde_json::to_value(&self.last_ussg).unwrap_or(Value::Null)
    }

    pub fn windows_tree_json(&self) -> Value {
        serde_json::to_value(&self.last_windows).unwrap_or_else(|_| json!([]))
    }

    pub fn refresh_observation(
        &mut self,
        include_byte_boxes: bool,
        max_nodes: usize,
        scope: &str,
    ) -> Result<(ScreenSceneGraph, Vec<DirtyTile>, LatentState), String> {
        let t_cap = Instant::now();
        let (frame, _) = self.bundle.frame_source.capture_linear_frame()?;
        let capture_ms = t_cap.elapsed().as_secs_f64() * 1000.0;

        let t_ground = Instant::now();
        self.frame_seq += 1;
        let slice = frame.as_slice();
        let dirty = self.hasher.diff_frame(&slice);

        let visual_boxes = if include_byte_boxes {
            extract_visual_boxes(&slice, None, max_nodes.min(32))
        } else {
            Vec::new()
        };

        let windows = self
            .bundle
            .window_source
            .as_mut()
            .and_then(|w| w.list_windows().ok())
            .unwrap_or_default();

        let focused_hint = if scope == "focused" {
            windows
                .iter()
                .find(|w| w.focused && !w.is_overlay)
                .and_then(|w| w.app_id.as_deref().or(w.title.as_deref()))
        } else {
            None
        };

        let semantic = self
            .bundle
            .semantic_source
            .as_mut()
            .and_then(|s| s.query_nodes_focused(focused_hint).ok())
            .unwrap_or_default();

        let filtered_semantic: Vec<_> = if scope == "focused" {
            if let Some(aw) = windows.iter().find(|w| w.focused && !w.is_overlay) {
                semantic
                    .into_iter()
                    .filter(|n| {
                        n.rect.x >= aw.rect.x - 4
                            && n.rect.y >= aw.rect.y - 4
                            && n.rect.x < aw.rect.x + aw.rect.width as i32 + 4
                            && n.rect.y < aw.rect.y + aw.rect.height as i32 + 4
                    })
                    .collect()
            } else {
                semantic
            }
        } else {
            semantic
        };

        let ussg = build_ussg(
            self.frame_seq,
            &self.bundle.output_name,
            &slice,
            if windows.is_empty() {
                None
            } else {
                Some(&windows)
            },
            if filtered_semantic.is_empty() {
                None
            } else {
                Some(&filtered_semantic)
            },
            &visual_boxes,
            max_nodes,
        );

        let latent = encode_latent_state(&ussg, &dirty, &visual_boxes);
        let grounding_ms = t_ground.elapsed().as_secs_f64() * 1000.0;

        self.metrics.frame_seq = self.frame_seq;
        self.metrics.last_capture_ms = capture_ms;
        self.metrics.last_grounding_ms = grounding_ms;
        self.metrics.last_dirty_tiles = dirty.len();

        self.last_frame = Some(frame);
        self.last_dirty = dirty.clone();
        self.last_windows = windows;
        self.last_ussg = Some(ussg.clone());
        self.last_latent = Some(latent.clone());

        Ok((ussg, dirty, latent))
    }

    pub fn tool_screen_observe(&mut self, args: &Value) -> Result<Value, String> {
        let scope = args
            .get("scope")
            .and_then(|v| v.as_str())
            .unwrap_or("focused");
        let include_byte_boxes = args
            .get("include_byte_boxes")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let max_nodes = args.get("max_nodes").and_then(|v| v.as_u64()).unwrap_or(48) as usize;

        let (ussg, dirty, _) = self.refresh_observation(include_byte_boxes, max_nodes, scope)?;
        Ok(json!({
            "ussg": ussg,
            "dirty_tiles_count": dirty.len(),
            "capability_level": self.bundle.manifest.level,
        }))
    }

    pub fn tool_screen_get_delta(&mut self, args: &Value) -> Result<Value, String> {
        let wait_ms = args.get("wait_ms").and_then(|v| v.as_u64()).unwrap_or(0);
        if wait_ms > 0 {
            thread::sleep(Duration::from_millis(wait_ms.min(2000)));
        }
        let prev = self.last_ussg.clone();
        let (curr, dirty, _) = self.refresh_observation(true, 48, "focused")?;
        let ussg_diff = prev.as_ref().map(|p| diff_ussg(p, &curr));
        Ok(json!({
            "frame_seq": curr.frame_seq,
            "dirty_tiles_count": dirty.len(),
            "dirty_tiles_sample": dirty.iter().take(32).collect::<Vec<_>>(),
            "ussg_diff": ussg_diff,
        }))
    }

    pub fn tool_screen_query(&mut self, args: &Value) -> Result<Value, String> {
        let role_filter = args
            .get("role")
            .and_then(|v| v.as_str())
            .map(|s| s.to_ascii_lowercase());
        let text_filter = args
            .get("text_contains")
            .and_then(|v| v.as_str())
            .map(|s| s.to_ascii_lowercase());

        let (ussg, _, _) = self.refresh_observation(true, 64, "all")?;
        let matches: Vec<_> = ussg
            .nodes
            .into_iter()
            .filter(|n| {
                if let Some(ref rf) = role_filter
                    && !n.role.to_ascii_lowercase().contains(rf)
                {
                    return false;
                }
                if let Some(ref tf) = text_filter {
                    let lbl = n.label.as_deref().unwrap_or("").to_ascii_lowercase();
                    if !lbl.contains(tf) {
                        return false;
                    }
                }
                true
            })
            .collect();

        Ok(json!({
            "frame_seq": ussg.frame_seq,
            "matches": matches,
        }))
    }

    pub fn tool_screen_inspect_patch(&mut self, args: &Value) -> Result<Value, String> {
        let rect_arr = args
            .get("rect")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Missing `rect: [x, y, w, h]`".to_string())?;
        if rect_arr.len() != 4 {
            return Err("`rect` must have 4 integers [x, y, w, h]".to_string());
        }
        let rect = Rect::new(
            rect_arr[0].as_i64().unwrap_or(0) as i32,
            rect_arr[1].as_i64().unwrap_or(0) as i32,
            rect_arr[2].as_u64().unwrap_or(1) as u32,
            rect_arr[3].as_u64().unwrap_or(1) as u32,
        );

        let (frame, _) = self.bundle.frame_source.capture_linear_frame()?;
        let scale = frame.scale_factor.max(0.1);
        let phys_rect = Rect::new(
            ((rect.x as f32) * scale).round() as i32,
            ((rect.y as f32) * scale).round() as i32,
            ((rect.width as f32) * scale).round().max(1.0) as u32,
            ((rect.height as f32) * scale).round().max(1.0) as u32,
        );

        let inspection = inspect_patch(&frame.as_slice(), phys_rect)
            .ok_or_else(|| "Inspection rect outside frame bounds".to_string())?;
        Ok(serde_json::to_value(inspection).unwrap_or_else(|_| json!({})))
    }

    pub fn tool_action_predict(&mut self, args: &Value) -> Result<Value, String> {
        let cands_val = args
            .get("candidate_actions")
            .ok_or_else(|| "Missing `candidate_actions`".to_string())?;
        let cands: Vec<CandidateActionSpec> = serde_json::from_value(cands_val.clone())
            .map_err(|e| format!("Invalid candidate_actions: {e}"))?;

        let (ussg, _, latent) = self.refresh_observation(true, 48, "focused")?;
        let ranked = score_candidate_actions(&latent, &ussg, &cands);
        Ok(json!({
            "frame_seq": ussg.frame_seq,
            "ranked_actions": ranked,
        }))
    }

    pub fn tool_screen_wait_change(&mut self, args: &Value) -> Result<Value, String> {
        let timeout_ms = args
            .get("timeout_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(1500)
            .min(10_000);
        let min_changed = args
            .get("min_changed_tiles")
            .and_then(|v| v.as_u64())
            .unwrap_or(1) as usize;
        let region = parse_optional_rect(args.get("region"));

        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let (frame, _) = self.bundle.frame_source.capture_linear_frame()?;
            self.frame_seq += 1;
            let dirty = self.hasher.diff_frame(&frame.as_slice());
            let matched = count_matching_tiles(&dirty, region, frame.scale_factor);
            self.last_frame = Some(frame);

            if matched >= min_changed {
                return Ok(json!({
                    "changed": true,
                    "frame_seq": self.frame_seq,
                    "matched_dirty_tiles": matched,
                }));
            }
            if Instant::now() >= deadline {
                return Ok(json!({
                    "changed": false,
                    "frame_seq": self.frame_seq,
                    "matched_dirty_tiles": 0,
                }));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    pub fn tool_input_pointer(&mut self, args: &Value) -> Result<Value, String> {
        let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("click");
        let x = args
            .get("x")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "Missing `x`".to_string())? as i32;
        let y = args
            .get("y")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "Missing `y`".to_string())? as i32;
        let verify = args.get("verify").and_then(|v| v.as_bool()).unwrap_or(true);
        let button = match args
            .get("button")
            .and_then(|v| v.as_str())
            .unwrap_or("left")
        {
            "right" => PointerButton::Right,
            "middle" => PointerButton::Middle,
            _ => PointerButton::Left,
        };

        let (pre_ussg, _, pre_latent) = self.refresh_observation(true, 48, "focused")?;
        let active_id = pre_ussg.active_window.as_ref().map(|w| w.id.as_str());
        let verdict = self.guardrails.check_pointer_action(
            x,
            y,
            self.bundle.logical_bounds,
            &self.last_windows,
            active_id,
        );
        if verdict != GuardrailVerdict::Allowed {
            return Ok(json!({
                "executed": false,
                "status": "blocked_by_guardrail",
                "guardrail": verdict,
            }));
        }

        let cand = CandidateActionSpec {
            action_id: format!("ptr_{kind}"),
            kind: kind.to_string(),
            x,
            y,
            target_uid: None,
        };
        let s_hat = predict_next_latent(&pre_latent, &pre_ussg, &cand);

        let t_exec = Instant::now();
        match kind {
            "move" => self
                .bundle
                .input_sink
                .send_input(InputEvent::PointerMoveAbs { x, y })?,
            "click" | "double_click" => {
                let count = if kind == "double_click" { 2 } else { 1 };
                self.bundle
                    .input_sink
                    .send_input(InputEvent::PointerMoveAbs { x, y })?;
                thread::sleep(Duration::from_millis(8));
                for _ in 0..count {
                    self.bundle
                        .input_sink
                        .send_input(InputEvent::PointerButton {
                            button,
                            pressed: true,
                        })?;
                    thread::sleep(Duration::from_millis(10));
                    self.bundle
                        .input_sink
                        .send_input(InputEvent::PointerButton {
                            button,
                            pressed: false,
                        })?;
                    if count == 2 {
                        thread::sleep(Duration::from_millis(25));
                    }
                }
            }
            "scroll" => {
                let dx = args.get("dx").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let dy = args.get("dy").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                self.bundle
                    .input_sink
                    .send_input(InputEvent::PointerMoveAbs { x, y })?;
                self.bundle
                    .input_sink
                    .send_input(InputEvent::PointerScroll { dx, dy })?;
            }
            other => return Err(format!("Unsupported pointer kind: {other}")),
        }

        if !verify {
            return Ok(json!({
                "executed": true,
                "status": "dispatched",
                "x": x,
                "y": y,
            }));
        }

        let target_region = Rect::new((x - 32).max(0), (y - 32).max(0), 64, 64);
        let (post_ussg, dirty, post_latent) =
            self.wait_and_capture_post_action(Some(target_region), 140)?;
        let verify_ms = t_exec.elapsed().as_secs_f64() * 1000.0;
        self.metrics.last_verify_ms = verify_ms;

        let eval = evaluate_transition(
            &pre_latent,
            &s_hat,
            &post_latent,
            &dirty,
            Some(target_region),
        );

        self.record_transition(TransitionRecord {
            timestamp_ns: now_ns(),
            pre_seq: pre_ussg.frame_seq,
            post_seq: post_ussg.frame_seq,
            action: cand,
            pre_latent: pre_latent.vec,
            predicted_latent: s_hat.vec,
            post_latent: post_latent.vec,
            evaluation: eval.clone(),
            pre_nodes_count: pre_ussg.nodes.len(),
            post_nodes_count: post_ussg.nodes.len(),
        });

        let status = match eval.verdict {
            ActionVerdict::NoEffect => "no_effect",
            ActionVerdict::UnexpectedTransition => "unexpected_transition",
            ActionVerdict::ExpectedTransition => "state_changed",
        };

        Ok(json!({
            "executed": true,
            "status": status,
            "verify_ms": verify_ms,
            "evaluation": eval,
            "ussg_diff": diff_ussg(&pre_ussg, &post_ussg),
        }))
    }

    pub fn tool_input_keyboard(&mut self, args: &Value) -> Result<Value, String> {
        let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("type");
        let verify = args.get("verify").and_then(|v| v.as_bool()).unwrap_or(true);

        let (pre_ussg, _, pre_latent) = self.refresh_observation(true, 48, "focused")?;
        let verdict = self.guardrails.check_keyboard_action(&self.last_windows);
        if verdict != GuardrailVerdict::Allowed {
            return Ok(json!({
                "executed": false,
                "status": "blocked_by_guardrail",
                "guardrail": verdict,
            }));
        }

        let t_exec = Instant::now();
        match kind {
            "type" => {
                let text = args
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "Missing `text` for kind='type'".to_string())?;
                self.bundle
                    .input_sink
                    .send_input(InputEvent::TypeText(text.to_string()))?;
            }
            "key" => {
                let key = args
                    .get("key")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "Missing `key` for kind='key'".to_string())?;
                let code = named_key_to_evdev(key)
                    .ok_or_else(|| format!("Unsupported key name: {key}"))?;
                self.bundle.input_sink.send_input(InputEvent::KeyCode {
                    code,
                    pressed: true,
                })?;
                thread::sleep(Duration::from_millis(8));
                self.bundle.input_sink.send_input(InputEvent::KeyCode {
                    code,
                    pressed: false,
                })?;
            }
            "combo" => {
                let keys = args
                    .get("keys")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| "Missing `keys: [...]` for kind='combo'".to_string())?;
                let mut codes = Vec::new();
                for k in keys {
                    let s = k.as_str().unwrap_or("");
                    let c = named_key_to_evdev(s)
                        .ok_or_else(|| format!("Unsupported key in combo: {s}"))?;
                    codes.push(c);
                }
                for &c in &codes {
                    self.bundle.input_sink.send_input(InputEvent::KeyCode {
                        code: c,
                        pressed: true,
                    })?;
                }
                thread::sleep(Duration::from_millis(10));
                for &c in codes.iter().rev() {
                    self.bundle.input_sink.send_input(InputEvent::KeyCode {
                        code: c,
                        pressed: false,
                    })?;
                }
            }
            other => return Err(format!("Unsupported keyboard kind: {other}")),
        }

        if !verify {
            return Ok(json!({ "executed": true, "status": "dispatched" }));
        }

        let (post_ussg, dirty, post_latent) = self.wait_and_capture_post_action(None, 140)?;
        let verify_ms = t_exec.elapsed().as_secs_f64() * 1000.0;
        self.metrics.last_verify_ms = verify_ms;

        let cand = CandidateActionSpec {
            action_id: format!("kbd_{kind}"),
            kind: kind.to_string(),
            x: 0,
            y: 0,
            target_uid: pre_ussg.active_window.as_ref().map(|w| w.id.clone()),
        };
        let s_hat = predict_next_latent(&pre_latent, &pre_ussg, &cand);
        let eval = evaluate_transition(&pre_latent, &s_hat, &post_latent, &dirty, None);

        self.record_transition(TransitionRecord {
            timestamp_ns: now_ns(),
            pre_seq: pre_ussg.frame_seq,
            post_seq: post_ussg.frame_seq,
            action: cand,
            pre_latent: pre_latent.vec,
            predicted_latent: s_hat.vec,
            post_latent: post_latent.vec,
            evaluation: eval.clone(),
            pre_nodes_count: pre_ussg.nodes.len(),
            post_nodes_count: post_ussg.nodes.len(),
        });

        let status = match eval.verdict {
            ActionVerdict::NoEffect => "no_effect",
            ActionVerdict::UnexpectedTransition => "unexpected_transition",
            ActionVerdict::ExpectedTransition => "state_changed",
        };

        Ok(json!({
            "executed": true,
            "status": status,
            "verify_ms": verify_ms,
            "evaluation": eval,
            "ussg_diff": diff_ussg(&pre_ussg, &post_ussg),
        }))
    }

    fn wait_and_capture_post_action(
        &mut self,
        _target_region: Option<Rect>,
        max_wait_ms: u64,
    ) -> Result<(ScreenSceneGraph, Vec<DirtyTile>, LatentState), String> {
        // Give the Wayland client + compositor ~15ms to commit damage,
        // then poll briefly until dirty tiles appear or timeout expires.
        thread::sleep(Duration::from_millis(15));
        let deadline = Instant::now() + Duration::from_millis(max_wait_ms);
        loop {
            let (ussg, dirty, latent) = self.refresh_observation(true, 48, "focused")?;
            if !dirty.is_empty() || Instant::now() >= deadline {
                return Ok((ussg, dirty, latent));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn record_transition(&mut self, rec: TransitionRecord) {
        let Some(ref path) = self.transition_log_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
            if let Ok(line) = serde_json::to_string(&rec) {
                if writeln!(f, "{line}").is_ok() {
                    self.metrics.transitions_recorded += 1;
                }
            }
        }
    }
}

fn parse_optional_rect(v: Option<&Value>) -> Option<Rect> {
    let arr = v?.as_array()?;
    if arr.len() != 4 {
        return None;
    }
    Some(Rect::new(
        arr[0].as_i64()? as i32,
        arr[1].as_i64()? as i32,
        arr[2].as_u64()? as u32,
        arr[3].as_u64()? as u32,
    ))
}

fn count_matching_tiles(dirty: &[DirtyTile], region: Option<Rect>, scale: f32) -> usize {
    match region {
        None => dirty.len(),
        Some(r) => {
            let s = scale.max(0.1);
            let px0 = ((r.x as f32) * s) as i32;
            let py0 = ((r.y as f32) * s) as i32;
            let px1 = px0 + ((r.width as f32) * s) as i32;
            let py1 = py0 + ((r.height as f32) * s) as i32;
            dirty
                .iter()
                .filter(|dt| {
                    let dx1 = dt.rect.x + dt.rect.width as i32;
                    let dy1 = dt.rect.y + dt.rect.height as i32;
                    dt.rect.x < px1 && dx1 > px0 && dt.rect.y < py1 && dy1 > py0
                })
                .count()
        }
    }
}

fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}
