use serde::Deserialize;
use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use subpixel_core::{Rect, WindowInfo, WindowTreeSource};

#[derive(Debug, Clone, Deserialize)]
pub struct HyprMonitorInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default)]
    pub focused: bool,
}

fn default_scale() -> f32 {
    1.0
}

#[derive(Debug, Clone, Deserialize)]
struct HyprClient {
    address: String,
    #[serde(default = "default_true")]
    mapped: bool,
    #[serde(default)]
    hidden: bool,
    at: [i32; 2],
    size: [u32; 2],
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    floating: bool,
    #[serde(rename = "focusHistoryID", default = "default_focus_hist")]
    focus_history_id: i32,
}

fn default_true() -> bool {
    true
}

fn default_focus_hist() -> i32 {
    999
}

#[derive(Debug, Clone, Deserialize)]
struct HyprActiveWindow {
    #[serde(default)]
    address: String,
}

pub fn discover_hypr_socket() -> Option<PathBuf> {
    let sig = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if let Ok(runtime) = env::var("XDG_RUNTIME_DIR") {
        let modern = PathBuf::from(runtime)
            .join("hypr")
            .join(&sig)
            .join(".socket.sock");
        if modern.exists() {
            return Some(modern);
        }
    }
    let legacy = PathBuf::from("/tmp/hypr").join(&sig).join(".socket.sock");
    if legacy.exists() {
        return Some(legacy);
    }
    None
}

fn hypr_ipc_query(sock_path: &PathBuf, cmd: &str) -> Result<String, String> {
    let mut stream = UnixStream::connect(sock_path).map_err(|e| {
        format!(
            "Failed to connect to Hyprland IPC {}: {e}",
            sock_path.display()
        )
    })?;
    stream
        .write_all(cmd.as_bytes())
        .map_err(|e| format!("Hyprland IPC write failed: {e}"))?;
    let mut buf = String::new();
    stream
        .read_to_string(&mut buf)
        .map_err(|e| format!("Hyprland IPC read failed: {e}"))?;
    Ok(buf)
}

pub fn parse_hypr_windows(
    clients_json: &str,
    active_addr: Option<&str>,
) -> Result<Vec<WindowInfo>, String> {
    let clients: Vec<HyprClient> = serde_json::from_str(clients_json)
        .map_err(|e| format!("Failed parsing Hyprland clients: {e}"))?;
    Ok(clients
        .into_iter()
        .filter(|c| c.mapped && !c.hidden && c.size[0] > 0 && c.size[1] > 0)
        .map(|c| {
            let focused = active_addr
                .filter(|a| !a.is_empty())
                .map(|a| a == c.address)
                .unwrap_or(c.focus_history_id == 0);
            WindowInfo {
                id: c.address,
                app_id: if c.class.is_empty() {
                    None
                } else {
                    Some(c.class)
                },
                title: if c.title.is_empty() {
                    None
                } else {
                    Some(c.title)
                },
                rect: Rect::new(c.at[0], c.at[1], c.size[0], c.size[1]),
                focused,
                is_overlay: c.floating && !focused,
            }
        })
        .collect())
}

pub fn query_active_hypr_monitor(sock_path: &PathBuf) -> Result<HyprMonitorInfo, String> {
    let raw = hypr_ipc_query(sock_path, "j/monitors")?;
    let monitors: Vec<HyprMonitorInfo> =
        serde_json::from_str(&raw).map_err(|e| format!("Failed parsing Hyprland monitors: {e}"))?;
    monitors
        .iter()
        .find(|m| m.focused)
        .cloned()
        .or_else(|| monitors.into_iter().next())
        .ok_or_else(|| "No active Hyprland monitor".to_string())
}

pub struct HyprlandIpcWindowTree {
    sock_path: PathBuf,
}

impl HyprlandIpcWindowTree {
    pub fn connect_auto() -> Result<Self, String> {
        let sock_path = discover_hypr_socket()
            .ok_or_else(|| "HYPRLAND_INSTANCE_SIGNATURE socket not found".to_string())?;
        let _ = query_active_hypr_monitor(&sock_path)?;
        Ok(Self { sock_path })
    }

    pub fn active_monitor(&self) -> Result<HyprMonitorInfo, String> {
        query_active_hypr_monitor(&self.sock_path)
    }
}

impl WindowTreeSource for HyprlandIpcWindowTree {
    fn backend_name(&self) -> &'static str {
        "hyprland-ipc"
    }

    fn list_windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        let clients_raw = hypr_ipc_query(&self.sock_path, "j/clients")?;
        let active_addr = hypr_ipc_query(&self.sock_path, "j/activewindow")
            .ok()
            .and_then(|s| serde_json::from_str::<HyprActiveWindow>(&s).ok())
            .map(|a| a.address);
        parse_hypr_windows(&clients_raw, active_addr.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyprland_clients_and_focus() {
        let json = r#"[
            {"address":"0x1a","mapped":true,"hidden":false,"at":[10,40],"size":[900,680],"class":"kitty","title":"shell","floating":false,"focusHistoryID":0},
            {"address":"0x2b","mapped":true,"hidden":false,"at":[100,100],"size":[300,200],"class":"wofi","title":"launcher","floating":true,"focusHistoryID":1},
            {"address":"0x3c","mapped":false,"hidden":true,"at":[0,0],"size":[100,100],"class":"bg","title":"hidden","floating":false,"focusHistoryID":2}
        ]"#;
        let wins = parse_hypr_windows(json, Some("0x1a")).expect("valid parse");
        assert_eq!(wins.len(), 2);
        assert!(wins[0].focused);
        assert!(!wins[0].is_overlay);
        assert_eq!(wins[0].app_id.as_deref(), Some("kitty"));
        assert!(!wins[1].focused);
        assert!(wins[1].is_overlay);
    }
}
