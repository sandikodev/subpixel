use serde::Deserialize;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use subpixel_core::{Rect, WindowInfo, WindowTreeSource};

const I3_IPC_MAGIC: &[u8; 6] = b"i3-ipc";
const MSG_GET_TREE: u32 = 4;
const MSG_GET_OUTPUTS: u32 = 3;

#[derive(Debug, Clone, Deserialize)]
pub struct SwayOutputInfo {
    pub name: String,
    pub active: bool,
    pub scale: Option<f32>,
    pub rect: SwayRect,
    pub current_mode: Option<SwayMode>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SwayMode {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SwayRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct SwayNode {
    id: u64,
    #[serde(rename = "type")]
    node_type: String,
    name: Option<String>,
    app_id: Option<String>,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    visible: Option<bool>,
    rect: SwayRect,
    #[serde(default)]
    nodes: Vec<SwayNode>,
    #[serde(default)]
    floating_nodes: Vec<SwayNode>,
    window_properties: Option<SwayWindowProps>,
}

#[derive(Debug, Clone, Deserialize)]
struct SwayWindowProps {
    class: Option<String>,
}

pub fn discover_sway_socket() -> Option<PathBuf> {
    if let Ok(sock) = env::var("SWAYSOCK") {
        let p = PathBuf::from(&sock);
        if p.exists() {
            return Some(p);
        }
    }
    let runtime = env::var("XDG_RUNTIME_DIR").ok()?;
    let entries = fs::read_dir(runtime).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        if s.starts_with("sway-ipc.") && s.ends_with(".sock") {
            return Some(entry.path());
        }
    }
    None
}

fn sway_ipc_query(sock_path: &PathBuf, msg_type: u32) -> Result<String, String> {
    let mut stream = UnixStream::connect(sock_path)
        .map_err(|e| format!("Failed to connect to Sway IPC {}: {e}", sock_path.display()))?;
    let mut header = [0u8; 14];
    header[..6].copy_from_slice(I3_IPC_MAGIC);
    header[6..10].copy_from_slice(&0u32.to_ne_bytes());
    header[10..14].copy_from_slice(&msg_type.to_ne_bytes());
    stream
        .write_all(&header)
        .map_err(|e| format!("Sway IPC write failed: {e}"))?;

    let mut resp_hdr = [0u8; 14];
    stream
        .read_exact(&mut resp_hdr)
        .map_err(|e| format!("Sway IPC read header failed: {e}"))?;
    if &resp_hdr[..6] != I3_IPC_MAGIC {
        return Err("Invalid Sway IPC magic in response".to_string());
    }
    let len = u32::from_ne_bytes([resp_hdr[6], resp_hdr[7], resp_hdr[8], resp_hdr[9]]) as usize;
    let mut payload = vec![0u8; len];
    stream
        .read_exact(&mut payload)
        .map_err(|e| format!("Sway IPC read payload failed: {e}"))?;
    String::from_utf8(payload).map_err(|e| format!("Invalid UTF-8 from Sway IPC: {e}"))
}

pub fn query_active_output(sock_path: &PathBuf) -> Result<SwayOutputInfo, String> {
    let raw = sway_ipc_query(sock_path, MSG_GET_OUTPUTS)?;
    let outputs: Vec<SwayOutputInfo> =
        serde_json::from_str(&raw).map_err(|e| format!("Failed parsing Sway outputs: {e}"))?;
    outputs
        .into_iter()
        .find(|o| o.active)
        .ok_or_else(|| "No active Sway output".to_string())
}

fn collect_windows(node: &SwayNode, is_floating: bool, out: &mut Vec<WindowInfo>) {
    let is_leaf_window = (node.node_type == "con" || node.node_type == "floating_con")
        && (node.app_id.is_some() || node.window_properties.is_some());

    if is_leaf_window && node.visible.unwrap_or(false) {
        let app_id = node
            .app_id
            .clone()
            .or_else(|| node.window_properties.as_ref().and_then(|p| p.class.clone()));
        out.push(WindowInfo {
            id: node.id.to_string(),
            app_id,
            title: node.name.clone(),
            rect: Rect::new(
                node.rect.x,
                node.rect.y,
                node.rect.width,
                node.rect.height,
            ),
            focused: node.focused,
            is_overlay: is_floating && !node.focused,
        });
    }

    for child in &node.nodes {
        collect_windows(child, false, out);
    }
    for child in &node.floating_nodes {
        collect_windows(child, true, out);
    }
}

pub struct SwayIpcWindowTree {
    sock_path: PathBuf,
}

impl SwayIpcWindowTree {
    pub fn connect_auto() -> Result<Self, String> {
        let sock_path = discover_sway_socket()
            .ok_or_else(|| "SWAYSOCK not found in environment or XDG_RUNTIME_DIR".to_string())?;
        let _ = query_active_output(&sock_path)?;
        Ok(Self { sock_path })
    }

    pub fn active_output(&self) -> Result<SwayOutputInfo, String> {
        query_active_output(&self.sock_path)
    }
}

impl WindowTreeSource for SwayIpcWindowTree {
    fn backend_name(&self) -> &'static str {
        "swayipc"
    }

    fn list_windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        let raw = sway_ipc_query(&self.sock_path, MSG_GET_TREE)?;
        let root: SwayNode =
            serde_json::from_str(&raw).map_err(|e| format!("Failed parsing Sway tree: {e}"))?;
        let mut out = Vec::new();
        collect_windows(&root, false, &mut out);
        Ok(out)
    }
}
