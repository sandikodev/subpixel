use crate::delta::VisualBox;
use crate::frame::{LinearFrameSlice, Rect};
use crate::pal::{SemanticNode, WindowInfo};
use crate::segment::region_edge_score;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UssgNode {
    pub uid: String,
    pub source: String,
    pub role: String,
    pub label: Option<String>,
    pub rect: Rect,
    pub center: [i32; 2],
    pub states: Vec<String>,
    pub confidence: f32,
    pub occluded: bool,
}

/// Unified Screen Scene Graph (USSG) delivered to agent harnesses without screenshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenSceneGraph {
    pub frame_seq: u64,
    pub output_name: String,
    pub logical_size: [u32; 2],
    pub physical_size: [u32; 2],
    pub scale: f32,
    pub active_window: Option<WindowInfo>,
    pub overlays: Vec<WindowInfo>,
    pub nodes: Vec<UssgNode>,
}

/// Diff summary between two USSG snapshots for token-efficient `screen_get_delta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UssgDiff {
    pub from_seq: u64,
    pub to_seq: u64,
    pub active_window_changed: bool,
    pub added_nodes: Vec<UssgNode>,
    pub removed_uids: Vec<String>,
}

#[inline]
fn rect_contains_point(r: &Rect, x: i32, y: i32) -> bool {
    x >= r.x
        && y >= r.y
        && x < r.x.saturating_add(r.width as i32)
        && y < r.y.saturating_add(r.height as i32)
}

#[inline]
fn rects_overlap(a: &Rect, b: &Rect) -> bool {
    let ax2 = a.x.saturating_add(a.width as i32);
    let ay2 = a.y.saturating_add(a.height as i32);
    let bx2 = b.x.saturating_add(b.width as i32);
    let by2 = b.y.saturating_add(b.height as i32);
    a.x < bx2 && ax2 > b.x && a.y < by2 && ay2 > b.y
}

/// Determine whether a screen point is occluded by a higher-z overlay or non-focused foreground window.
pub fn find_occluding_surface<'a>(
    x: i32,
    y: i32,
    windows: &'a [WindowInfo],
    target_window_id: Option<&str>,
) -> Option<&'a WindowInfo> {
    // Overlays (`layer-shell` like waybar, rofi, mako) always occlude normal windows.
    for w in windows {
        if w.is_overlay && rect_contains_point(&w.rect, x, y) {
            return Some(w);
        }
    }
    if let Some(tid) = target_window_id {
        for w in windows {
            if w.focused && w.id != tid && rect_contains_point(&w.rect, x, y) {
                return Some(w);
            }
        }
    }
    None
}

/// Fuse optional compositor windows, optional semantic nodes, and mandatory byte boxes into a compact USSG.
pub fn build_ussg(
    frame_seq: u64,
    output_name: &str,
    frame: &LinearFrameSlice<'_>,
    windows: Option<&[WindowInfo]>,
    semantic_nodes: Option<&[SemanticNode]>,
    visual_boxes: &[VisualBox],
    max_nodes: usize,
) -> ScreenSceneGraph {
    let scale = if frame.scale_factor > 0.0 {
        frame.scale_factor
    } else {
        1.0
    };
    let logical_w = ((frame.width as f32) / scale).round() as u32;
    let logical_h = ((frame.height as f32) / scale).round() as u32;

    let root_fallback = WindowInfo {
        id: "root_surface".to_string(),
        app_id: None,
        title: Some("SingleRootSurface".to_string()),
        rect: Rect::new(0, 0, logical_w, logical_h),
        focused: true,
        is_overlay: false,
    };

    let win_slice = windows.unwrap_or(&[]);
    let overlays: Vec<WindowInfo> = win_slice.iter().filter(|w| w.is_overlay).cloned().collect();
    let active_window = win_slice
        .iter()
        .find(|w| w.focused && !w.is_overlay)
        .cloned()
        .or_else(|| win_slice.iter().find(|w| !w.is_overlay).cloned())
        .or(Some(root_fallback));

    let active_id = active_window.as_ref().map(|w| w.id.as_str());
    let mut nodes = Vec::new();

    if let Some(sem) = semantic_nodes {
        for s in sem {
            if !s.visible || s.rect.width == 0 || s.rect.height == 0 {
                continue;
            }
            let cx = s.rect.x + (s.rect.width as i32) / 2;
            let cy = s.rect.y + (s.rect.height as i32) / 2;
            let occluded = find_occluding_surface(cx, cy, win_slice, active_id).is_some();

            // Cross-validate semantic rect against actual byte buffer contrast
            let phys_rect = Rect::new(
                ((s.rect.x as f32) * scale) as i32,
                ((s.rect.y as f32) * scale) as i32,
                ((s.rect.width as f32) * scale).max(1.0) as u32,
                ((s.rect.height as f32) * scale).max(1.0) as u32,
            );
            let edge_score = region_edge_score(frame, phys_rect);
            let (source, confidence) = if edge_score >= 0.08 {
                ("hybrid(semantic+byte)".to_string(), 0.98)
            } else {
                ("semantic_only".to_string(), 0.70)
            };

            let mut states = Vec::new();
            if s.enabled {
                states.push("enabled".to_string());
            }
            if s.focused {
                states.push("focused".to_string());
            }
            if s.visible {
                states.push("visible".to_string());
            }

            nodes.push(UssgNode {
                uid: format!("s_{}", s.id),
                source,
                role: s.role.clone(),
                label: s.label.clone(),
                rect: s.rect,
                center: [cx, cy],
                states,
                confidence,
                occluded,
            });
            if nodes.len() >= max_nodes {
                break;
            }
        }
    }

    // Fill gaps with byte-segmented visual boxes that do not heavily duplicate semantic boxes
    for (idx, vb) in visual_boxes.iter().enumerate() {
        if nodes.len() >= max_nodes {
            break;
        }
        let logical_rect = Rect::new(
            ((vb.rect.x as f32) / scale).round() as i32,
            ((vb.rect.y as f32) / scale).round() as i32,
            ((vb.rect.width as f32) / scale).round().max(1.0) as u32,
            ((vb.rect.height as f32) / scale).round().max(1.0) as u32,
        );
        let cx = logical_rect.x + (logical_rect.width as i32) / 2;
        let cy = logical_rect.y + (logical_rect.height as i32) / 2;

        let already_covered = nodes
            .iter()
            .any(|n| n.source.starts_with("hybrid") && rects_overlap(&n.rect, &logical_rect));
        if already_covered {
            continue;
        }

        let occluded = overlays
            .iter()
            .any(|o| rect_contains_point(&o.rect, cx, cy));
        nodes.push(UssgNode {
            uid: format!("b_{idx:03}_{:04x}", vb.signature & 0xffff),
            source: "byte_segment".to_string(),
            role: "visual_region".to_string(),
            label: None,
            rect: logical_rect,
            center: [cx, cy],
            states: vec!["visible".to_string()],
            confidence: (0.60 + vb.edge_density.min(0.35)).min(0.92),
            occluded,
        });
    }

    ScreenSceneGraph {
        frame_seq,
        output_name: output_name.to_string(),
        logical_size: [logical_w, logical_h],
        physical_size: [frame.width, frame.height],
        scale,
        active_window,
        overlays,
        nodes,
    }
}

pub fn diff_ussg(prev: &ScreenSceneGraph, curr: &ScreenSceneGraph) -> UssgDiff {
    let prev_uids: std::collections::HashSet<&str> =
        prev.nodes.iter().map(|n| n.uid.as_str()).collect();
    let curr_uids: std::collections::HashSet<&str> =
        curr.nodes.iter().map(|n| n.uid.as_str()).collect();

    let added_nodes = curr
        .nodes
        .iter()
        .filter(|n| !prev_uids.contains(n.uid.as_str()))
        .cloned()
        .collect();
    let removed_uids = prev
        .nodes
        .iter()
        .filter(|n| !curr_uids.contains(n.uid.as_str()))
        .map(|n| n.uid.clone())
        .collect();

    let prev_id = prev.active_window.as_ref().map(|w| w.id.as_str());
    let curr_id = curr.active_window.as_ref().map(|w| w.id.as_str());

    UssgDiff {
        from_seq: prev.frame_seq,
        to_seq: curr.frame_seq,
        active_window_changed: prev_id != curr_id,
        added_nodes,
        removed_uids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delta::VisualBox;
    use crate::frame::{OwnedLinearFrame, PixelFormat};

    #[test]
    fn graceful_degradation_when_window_and_semantic_sources_absent() {
        let frame = OwnedLinearFrame {
            data: vec![30, 30, 46, 255].repeat(128 * 96),
            width: 128,
            height: 96,
            stride: 128 * 4,
            format: PixelFormat::Bgra8,
            scale_factor: 1.0,
        };
        let boxes = vec![VisualBox {
            rect: Rect::new(16, 16, 48, 32),
            edge_density: 0.4,
            signature: 0x1234,
        }];

        let ussg = build_ussg(1, "eDP-1", &frame.as_slice(), None, None, &boxes, 32);
        assert_eq!(
            ussg.active_window.as_ref().unwrap().title.as_deref(),
            Some("SingleRootSurface")
        );
        assert_eq!(ussg.nodes.len(), 1);
        assert_eq!(ussg.nodes[0].source, "byte_segment");
        assert_eq!(ussg.nodes[0].center, [40, 32]);
        assert!(!ussg.nodes[0].occluded);
    }

    #[test]
    fn overlay_marks_underlying_semantic_node_occluded() {
        let frame = OwnedLinearFrame {
            data: vec![30, 30, 46, 255].repeat(128 * 96),
            width: 128,
            height: 96,
            stride: 128 * 4,
            format: PixelFormat::Bgra8,
            scale_factor: 1.0,
        };
        let windows = vec![
            WindowInfo {
                id: "chrome".into(),
                app_id: Some("google-chrome".into()),
                title: Some("App".into()),
                rect: Rect::new(0, 0, 128, 96),
                focused: true,
                is_overlay: false,
            },
            WindowInfo {
                id: "mako".into(),
                app_id: Some("mako".into()),
                title: Some("Notification".into()),
                rect: Rect::new(20, 10, 60, 40),
                focused: false,
                is_overlay: true,
            },
        ];
        let sem = vec![SemanticNode {
            id: "btn1".into(),
            role: "push_button".into(),
            label: Some("Save".into()),
            rect: Rect::new(30, 20, 30, 20),
            enabled: true,
            focused: false,
            visible: true,
        }];

        let ussg = build_ussg(
            2,
            "eDP-1",
            &frame.as_slice(),
            Some(&windows),
            Some(&sem),
            &[],
            32,
        );
        assert_eq!(ussg.nodes.len(), 1);
        assert!(ussg.nodes[0].occluded);
    }
}
