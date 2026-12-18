pub mod delta;
pub mod frame;
pub mod guardrails;
pub mod jepa;
pub mod pal;
pub mod segment;
pub mod ussg;

pub use delta::{ByteFrameDelta, DirtyTile, FrameByteStats, TileHasher, VisualBox};
pub use frame::{LinearFrameSlice, OwnedLinearFrame, PixelFormat, Rect};
pub use guardrails::{GuardrailConfig, GuardrailEngine, GuardrailVerdict};
pub use jepa::{
    ActionScore, ActionVerdict, CandidateActionSpec, LATENT_DIM, LatentState, TransitionEvaluation,
    TransitionRecord, encode_latent_state, evaluate_transition, predict_next_latent,
    score_candidate_actions,
};
pub use pal::{
    CapabilityLevel, CapabilityManifest, CoordinateSpace, FrameSource, InputEvent, InputSink,
    PointerButton, ProbeEntry, SemanticNode, SemanticTreeSource, WindowInfo, WindowTreeSource,
};
pub use segment::{PatchInspection, extract_visual_boxes, inspect_patch, region_edge_score};
pub use ussg::{
    ScreenSceneGraph, UssgDiff, UssgNode, build_ussg, diff_ussg, find_occluding_surface,
};
