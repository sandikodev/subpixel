use crate::frame::{OwnedLinearFrame, Rect};
use serde::{Deserialize, Serialize};

/// Coordinate system declared by an `InputSink` or `FrameSource`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoordinateSpace {
    LogicalOutput,
    PhysicalOutput,
    NormalizedU16,
}

/// Overall runtime capability tier after zero-config probing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapabilityLevel {
    Full,
    VisualAndWindow,
    MinimalByteOnly,
}

/// Result of probing a single protocol/API candidate during startup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeEntry {
    pub axis: String,
    pub candidate: String,
    pub available: bool,
    pub reason: String,
}

/// Runtime CapabilityManifest exposed via `subpixel://telemetry/capabilities`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityManifest {
    pub level: CapabilityLevel,
    pub frame_backend: String,
    pub input_backend: String,
    pub window_tree_backend: Option<String>,
    pub semantic_tree_backend: Option<String>,
    pub coordinate_space: CoordinateSpace,
    pub probe_report: Vec<ProbeEntry>,
}

/// Mandatory PAL trait: acquires linear frame bytes and optional driver damage rects.
pub trait FrameSource: Send {
    fn backend_name(&self) -> &'static str;
    fn capture_linear_frame(&mut self) -> Result<(OwnedLinearFrame, Vec<Rect>), String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointerButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputEvent {
    PointerMoveAbs {
        x: i32,
        y: i32,
    },
    PointerButton {
        button: PointerButton,
        pressed: bool,
    },
    PointerScroll {
        dx: i32,
        dy: i32,
    },
    KeyCode {
        code: u32,
        pressed: bool,
    },
    TypeText(String),
}

/// Mandatory PAL trait: executes deterministic pointer and keyboard events.
pub trait InputSink: Send {
    fn backend_name(&self) -> &'static str;
    fn coordinate_space(&self) -> CoordinateSpace;
    fn send_input(&mut self, event: InputEvent) -> Result<(), String>;
}

/// Window/surface metadata from compositor or OS window manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: String,
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub rect: Rect,
    pub focused: bool,
    pub is_overlay: bool,
}

/// Optional PAL trait (best-effort): returns active windows and overlays.
pub trait WindowTreeSource: Send {
    fn backend_name(&self) -> &'static str;
    fn list_windows(&mut self) -> Result<Vec<WindowInfo>, String>;
}

/// Semantic UI element from AT-SPI2 / AccessKit / UIAutomation / AXUIElement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticNode {
    pub id: String,
    pub role: String,
    pub label: Option<String>,
    pub rect: Rect,
    pub enabled: bool,
    pub focused: bool,
    pub visible: bool,
}

/// Optional PAL trait (best-effort): returns semantic accessibility nodes.
pub trait SemanticTreeSource: Send {
    fn backend_name(&self) -> &'static str;
    fn query_nodes(&mut self) -> Result<Vec<SemanticNode>, String>;

    /// Optional hint-filtered query (e.g., restrict D-Bus traversal to focused window/app).
    fn query_nodes_focused(
        &mut self,
        _app_hint: Option<&str>,
    ) -> Result<Vec<SemanticNode>, String> {
        self.query_nodes()
    }
}
