use crate::delta::{DirtyTile, VisualBox};
use crate::frame::Rect;
use crate::ussg::ScreenSceneGraph;
use serde::{Deserialize, Serialize};

pub const LATENT_DIM: usize = 32;

/// Deterministic 32-dim heuristic baseline state vector `s_t` fusing USSG occupancy + byte delta strips.
///
/// NOTE (2026-12-21): This is the pre-ML baseline encoder/scorer kept for schema stability and
/// `TransitionRecord` collection. A trained neural `GUI-JEPA` encoder + scoring head (see `docs/11`)
/// is tracked for Gate 4 once real transition corpora are gathered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatentState {
    pub frame_seq: u64,
    pub vec: [f32; LATENT_DIM],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionVerdict {
    ExpectedTransition,
    NoEffect,
    UnexpectedTransition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateActionSpec {
    pub action_id: String,
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub target_uid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionScore {
    pub action_id: String,
    pub predicted_state_gain: f32,
    pub confidence: f32,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionEvaluation {
    pub verdict: ActionVerdict,
    pub state_delta_l2: f32,
    pub prediction_energy: f32,
    pub dirty_tiles_count: usize,
    pub target_region_changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionRecord {
    pub timestamp_ns: u64,
    pub pre_seq: u64,
    pub post_seq: u64,
    pub action: CandidateActionSpec,
    pub pre_latent: [f32; LATENT_DIM],
    pub predicted_latent: [f32; LATENT_DIM],
    pub post_latent: [f32; LATENT_DIM],
    pub evaluation: TransitionEvaluation,
    pub pre_nodes_count: usize,
    pub post_nodes_count: usize,
}

/// Encode hybrid USSG + raw byte-level signals into an L2-normalized latent vector `s_t`.
///
/// Layout of the 32-dim latent vector:
/// - `[0..16]`: 4x4 spatial visual/semantic occupancy energy grid
/// - `[16..24]`: semantic vs byte node statistics & active window ratio
/// - `[24..32]`: localized dirty-tile activity across 8 horizontal/vertical strips
pub fn encode_latent_state(
    ussg: &ScreenSceneGraph,
    dirty_tiles: &[DirtyTile],
    visual_boxes: &[VisualBox],
) -> LatentState {
    let mut v = [0.0f32; LATENT_DIM];
    let w = ussg.logical_size[0].max(1) as f32;
    let h = ussg.logical_size[1].max(1) as f32;

    for node in &ussg.nodes {
        let qx = (((node.center[0].max(0) as f32) / w) * 4.0).clamp(0.0, 3.0) as usize;
        let qy = (((node.center[1].max(0) as f32) / h) * 4.0).clamp(0.0, 3.0) as usize;
        v[qy * 4 + qx] += node.confidence;
    }

    for vb in visual_boxes {
        let cx = vb.rect.x as f32 + (vb.rect.width as f32) * 0.5;
        let cy = vb.rect.y as f32 + (vb.rect.height as f32) * 0.5;
        let qx = ((cx / (ussg.physical_size[0].max(1) as f32)) * 4.0).clamp(0.0, 3.0) as usize;
        let qy = ((cy / (ussg.physical_size[1].max(1) as f32)) * 4.0).clamp(0.0, 3.0) as usize;
        v[qy * 4 + qx] += vb.edge_density;
    }

    let total_nodes = ussg.nodes.len() as f32;
    let hybrid_nodes = ussg
        .nodes
        .iter()
        .filter(|n| n.source.starts_with("hybrid"))
        .count() as f32;
    let occluded_nodes = ussg.nodes.iter().filter(|n| n.occluded).count() as f32;

    v[16] = (total_nodes / 64.0).min(1.0);
    v[17] = if total_nodes > 0.0 {
        hybrid_nodes / total_nodes
    } else {
        0.0
    };
    v[18] = if total_nodes > 0.0 {
        occluded_nodes / total_nodes
    } else {
        0.0
    };
    v[19] = (ussg.overlays.len() as f32 / 8.0).min(1.0);

    if let Some(ref aw) = ussg.active_window {
        v[20] = (aw.rect.width as f32 / w).clamp(0.0, 1.0);
        v[21] = (aw.rect.height as f32 / h).clamp(0.0, 1.0);
    }
    v[22] = (visual_boxes.len() as f32 / 64.0).min(1.0);
    v[23] = (dirty_tiles.len() as f32 / 512.0).min(1.0);

    let mut strip_x = [0u32; 4];
    let mut strip_y = [0u32; 4];
    for t in dirty_tiles {
        let sx = (((t.rect.x.max(0) as f32) / (ussg.physical_size[0].max(1) as f32)) * 4.0)
            .clamp(0.0, 3.0) as usize;
        let sy = (((t.rect.y.max(0) as f32) / (ussg.physical_size[1].max(1) as f32)) * 4.0)
            .clamp(0.0, 3.0) as usize;
        strip_x[sx] += 1;
        strip_y[sy] += 1;
    }
    for i in 0..4 {
        v[24 + i] = (strip_x[i] as f32 / 128.0).min(1.0);
        v[28 + i] = (strip_y[i] as f32 / 128.0).min(1.0);
    }

    // L2 normalize so cosine/squared distance stays bounded in [0, 4]
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-6 {
        for x in &mut v {
            *x /= norm;
        }
    }

    LatentState {
        frame_seq: ussg.frame_seq,
        vec: v,
    }
}

/// Action-conditioned heuristic perturbation predicting expected `s_hat_{t+1}` from `s_t` and `a_t`.
pub fn predict_next_latent(
    s_t: &LatentState,
    ussg: &ScreenSceneGraph,
    action: &CandidateActionSpec,
) -> LatentState {
    let mut pred = s_t.vec;
    let w = ussg.logical_size[0].max(1) as f32;
    let h = ussg.logical_size[1].max(1) as f32;

    let qx = (((action.x.max(0) as f32) / w) * 4.0).clamp(0.0, 3.0) as usize;
    let qy = (((action.y.max(0) as f32) / h) * 4.0).clamp(0.0, 3.0) as usize;

    let (cell_delta, activity_delta, strip_delta) = match action.kind.as_str() {
        "move" => (0.04, 0.02, 0.03),
        "scroll" => (0.10, 0.14, 0.10),
        "type" | "key" | "combo" => (0.14, 0.10, 0.08),
        _ => (0.18, 0.08, 0.12),
    };

    pred[qy * 4 + qx] += cell_delta;
    pred[23] += activity_delta;
    pred[24 + qx] += strip_delta;
    pred[28 + qy] += strip_delta;

    let norm = pred.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-6 {
        for x in &mut pred {
            *x /= norm;
        }
    }

    LatentState {
        frame_seq: s_t.frame_seq + 1,
        vec: pred,
    }
}

/// Rank candidate actions using grounding confidence + bounded heuristic state-gain signal.
///
/// Confidence dominates so dense grounded UI controls are never outranked by empty quadrants
/// purely because L2-renormalization inflates sparse-cell deltas.
pub fn score_candidate_actions(
    s_t: &LatentState,
    ussg: &ScreenSceneGraph,
    candidates: &[CandidateActionSpec],
) -> Vec<ActionScore> {
    let mut scores: Vec<ActionScore> = candidates
        .iter()
        .map(|cand| {
            let matching_node = ussg.nodes.iter().find(|n| {
                cand.target_uid.as_deref() == Some(n.uid.as_str())
                    || (cand.x >= n.rect.x
                        && cand.y >= n.rect.y
                        && cand.x < n.rect.x + n.rect.width as i32
                        && cand.y < n.rect.y + n.rect.height as i32)
            });

            let s_hat = predict_next_latent(s_t, ussg, cand);
            let raw_gain = l2_sq(&s_t.vec, &s_hat.vec).sqrt().clamp(0.0, 1.0);

            let (conf, rationale) = match matching_node {
                Some(n) if n.occluded => (
                    0.05,
                    format!("Target {} is occluded by higher-z surface", n.uid),
                ),
                Some(n) => (
                    n.confidence,
                    format!("Grounded on {} ({}, {})", n.uid, n.source, n.role),
                ),
                None => (
                    0.35,
                    "Ungrounded raw coordinate; relies on byte-delta verification".to_string(),
                ),
            };

            ActionScore {
                action_id: cand.action_id.clone(),
                predicted_state_gain: conf * (0.5 + 0.5 * raw_gain),
                confidence: conf,
                rationale,
            }
        })
        .collect();

    scores.sort_by(|a, b| b.predicted_state_gain.total_cmp(&a.predicted_state_gain));
    scores
}

/// Evaluate post-action transition energy `E(s_{t+1}, s_hat_{t+1})` and classify outcome.
pub fn evaluate_transition(
    s_t: &LatentState,
    s_hat: &LatentState,
    s_next: &LatentState,
    dirty_tiles: &[DirtyTile],
    target_region: Option<Rect>,
) -> TransitionEvaluation {
    let state_delta_l2 = l2_sq(&s_t.vec, &s_next.vec);
    let prediction_energy = l2_sq(&s_hat.vec, &s_next.vec);

    let target_region_changed = match target_region {
        Some(tr) => dirty_tiles.iter().any(|dt| {
            let rx2 = tr.x + tr.width as i32;
            let ry2 = tr.y + tr.height as i32;
            let dx2 = dt.rect.x + dt.rect.width as i32;
            let dy2 = dt.rect.y + dt.rect.height as i32;
            dt.rect.x < rx2 && dx2 > tr.x && dt.rect.y < ry2 && dy2 > tr.y
        }),
        None => !dirty_tiles.is_empty(),
    };

    let verdict = if dirty_tiles.is_empty()
        || (!target_region_changed && dirty_tiles.len() <= 4 && state_delta_l2 < 0.08)
    {
        ActionVerdict::NoEffect
    } else if prediction_energy > 0.35 && dirty_tiles.len() > 200 {
        ActionVerdict::UnexpectedTransition
    } else {
        ActionVerdict::ExpectedTransition
    };

    TransitionEvaluation {
        verdict,
        state_delta_l2,
        prediction_energy,
        dirty_tiles_count: dirty_tiles.len(),
        target_region_changed,
    }
}

#[inline]
fn l2_sq(a: &[f32; LATENT_DIM], b: &[f32; LATENT_DIM]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| {
            let d = x - y;
            d * d
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ussg::UssgNode;

    #[test]
    fn jepa_scores_grounded_action_and_detects_no_effect() {
        let ussg = ScreenSceneGraph {
            frame_seq: 1,
            output_name: "eDP-1".into(),
            logical_size: [1366, 768],
            physical_size: [1366, 768],
            scale: 1.0,
            active_window: None,
            overlays: vec![],
            nodes: vec![
                UssgNode {
                    uid: "n_btn".into(),
                    source: "hybrid(semantic+byte)".into(),
                    role: "push_button".into(),
                    label: Some("OK".into()),
                    rect: Rect::new(600, 400, 100, 40),
                    center: [650, 420],
                    states: vec!["enabled".into()],
                    confidence: 0.98,
                    occluded: false,
                },
                UssgNode {
                    uid: "n_occ".into(),
                    source: "semantic_only".into(),
                    role: "push_button".into(),
                    label: Some("Blocked".into()),
                    rect: Rect::new(100, 100, 80, 30),
                    center: [140, 115],
                    states: vec!["enabled".into()],
                    confidence: 0.70,
                    occluded: true,
                },
            ],
        };

        let s_t = encode_latent_state(&ussg, &[], &[]);
        let cands = vec![
            CandidateActionSpec {
                action_id: "click_ok".into(),
                kind: "click".into(),
                x: 650,
                y: 420,
                target_uid: Some("n_btn".into()),
            },
            CandidateActionSpec {
                action_id: "click_blocked".into(),
                kind: "click".into(),
                x: 140,
                y: 115,
                target_uid: Some("n_occ".into()),
            },
        ];
        let ranked = score_candidate_actions(&s_t, &ussg, &cands);
        assert_eq!(ranked[0].action_id, "click_ok");
        assert!(ranked[0].predicted_state_gain > ranked[1].predicted_state_gain);

        let s_hat = predict_next_latent(&s_t, &ussg, &cands[0]);
        let eval_noop =
            evaluate_transition(&s_t, &s_hat, &s_t, &[], Some(Rect::new(600, 400, 100, 40)));
        assert_eq!(eval_noop.verdict, ActionVerdict::NoEffect);
    }
}
