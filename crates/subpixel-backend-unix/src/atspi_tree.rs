use std::collections::VecDeque;
use std::env;
use std::time::{Duration, Instant};
use subpixel_core::{Rect, SemanticNode, SemanticTreeSource};
use zbus::{Connection, OwnedObjectPath, Proxy, block_on};

const MAX_AST_NODES: usize = 64;
const MAX_AST_DEPTH: usize = 9;
const MAX_QUERY_BUDGET_MS: u64 = 25;
const MAX_CHILDREN_PER_NODE: usize = 32;

const MAX_BROWSER_NODES: usize = 160;
const MAX_BROWSER_DEPTH: usize = 16;
const MAX_BROWSER_BUDGET_MS: u64 = 60;
const MAX_BROWSER_CHILDREN: usize = 64;
const MAX_TEXT_LABEL_CHARS: usize = 240;

fn is_browser_hint(hint: Option<&str>) -> bool {
    let Some(h) = hint else {
        return false;
    };
    let lc = h.to_ascii_lowercase();
    [
        "chrome", "chromium", "firefox", "brave", "vivaldi", "edge", "zen",
    ]
    .iter()
    .any(|k| lc.contains(k))
}

fn truncate_label(s: String) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= MAX_TEXT_LABEL_CHARS {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(MAX_TEXT_LABEL_CHARS).collect();
        out.push('…');
        out
    }
}

/// Discover the isolated AT-SPI2 accessibility bus address via the user D-Bus session.
pub fn discover_atspi_bus_address() -> Result<String, String> {
    block_on(async {
        let conn = if env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() {
            Connection::session()
                .await
                .map_err(|e| format!("Session D-Bus connection failed: {e}"))?
        } else {
            let runtime = env::var("XDG_RUNTIME_DIR").map_err(|_| {
                "Neither DBUS_SESSION_BUS_ADDRESS nor XDG_RUNTIME_DIR is set".to_string()
            })?;
            let addr = format!("unix:path={runtime}/bus");
            zbus::connection::Builder::address(addr.as_str())
                .build()
                .await
                .map_err(|e| format!("Invalid session D-Bus addr {addr}: {e}"))?
        };

        let status_proxy =
            Proxy::new(&conn, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status").await;
        if let Ok(sp) = status_proxy {
            let enabled: Result<bool, _> = sp.get_property("IsEnabled").await;
            if matches!(enabled, Ok(false)) {
                let _ = sp.set_property("IsEnabled", true).await;
            }
        }

        let proxy = Proxy::new(&conn, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")
            .await
            .map_err(|e| format!("org.a11y.Bus proxy failed: {e}"))?;
        let addr: String = proxy
            .call("GetAddress", &())
            .await
            .map_err(|e| format!("org.a11y.Bus.GetAddress failed: {e}"))?;
        if addr.is_empty() {
            return Err("org.a11y.Bus returned empty address".to_string());
        }
        Ok(addr)
    })
}

pub struct AtSpiSemanticSource {
    a11y_conn: Connection,
}

impl AtSpiSemanticSource {
    pub fn connect_auto() -> Result<Self, String> {
        let addr = discover_atspi_bus_address()?;
        let a11y_conn = block_on(async {
            zbus::connection::Builder::address(addr.as_str())
                .build()
                .await
                .map_err(|e| format!("Failed connecting to AT-SPI2 bus {addr}: {e}"))
        })?;
        Ok(Self { a11y_conn })
    }

    fn query_inner(&mut self, app_hint: Option<&str>) -> Result<Vec<SemanticNode>, String> {
        let conn = self.a11y_conn.clone();
        let browser_mode = is_browser_hint(app_hint);
        let max_nodes = if browser_mode {
            MAX_BROWSER_NODES
        } else {
            MAX_AST_NODES
        };
        let max_depth = if browser_mode {
            MAX_BROWSER_DEPTH
        } else {
            MAX_AST_DEPTH
        };
        let budget_ms = if browser_mode {
            MAX_BROWSER_BUDGET_MS
        } else {
            MAX_QUERY_BUDGET_MS
        };
        let max_children = if browser_mode {
            MAX_BROWSER_CHILDREN
        } else {
            MAX_CHILDREN_PER_NODE
        };
        let hint_lc = app_hint.map(|s| s.to_ascii_lowercase());
        block_on(async move {
            let t0 = Instant::now();
            let budget = Duration::from_millis(budget_ms);

            let root_proxy = Proxy::new(
                &conn,
                "org.a11y.atspi.Registry",
                "/org/a11y/atspi/accessible/root",
                "org.a11y.atspi.Accessible",
            )
            .await
            .map_err(|e| format!("AT-SPI2 root proxy failed: {e}"))?;

            let app_refs: Vec<(String, OwnedObjectPath)> = root_proxy
                .call("GetChildren", &())
                .await
                .map_err(|e| format!("AT-SPI2 root GetChildren failed: {e}"))?;

            let mut results = Vec::new();
            let mut queue: VecDeque<(String, OwnedObjectPath, usize)> = VecDeque::new();

            // Pre-filter top-level applications when an app hint is provided
            for (bus, path) in app_refs {
                if t0.elapsed() >= budget {
                    break;
                }
                if let Some(ref h) = hint_lc
                    && let Ok(app_proxy) = Proxy::new(
                        &conn,
                        bus.as_str(),
                        path.as_str(),
                        "org.a11y.atspi.Accessible",
                    )
                    .await
                {
                    let app_name: String = app_proxy.get_property("Name").await.unwrap_or_default();
                    let app_lc = app_name.to_ascii_lowercase();
                    if !app_lc.is_empty() && !h.contains(&app_lc) && !app_lc.contains(h) {
                        continue;
                    }
                }
                queue.push_back((bus, path, 0));
            }

            while let Some((bus, path, depth)) = queue.pop_front() {
                if results.len() >= max_nodes || depth > max_depth || t0.elapsed() >= budget {
                    break;
                }
                let acc_proxy = match Proxy::new(
                    &conn,
                    bus.as_str(),
                    path.as_str(),
                    "org.a11y.atspi.Accessible",
                )
                .await
                {
                    Ok(p) => p,
                    Err(_) => continue,
                };

                // Prune non-showing branches early (e.g., unfocused Chrome tabs/windows)
                let states: Vec<u32> = acc_proxy.call("GetState", &()).await.unwrap_or_default();
                let word0 = *states.first().unwrap_or(&0);
                let enabled = (word0 & (1 << 9)) != 0;
                let focused = (word0 & (1 << 11)) != 0;
                let showing = (word0 & (1 << 23)) != 0;
                let visible = (word0 & (1 << 29)) != 0 || showing;

                if depth >= 1 && !showing {
                    continue;
                }

                if depth >= 1 && visible {
                    // Use locale-independent `GetRoleName` first, falling back to `GetLocalizedRoleName`.
                    let role: String =
                        match acc_proxy.call::<_, _, String>("GetRoleName", &()).await {
                            Ok(r) if !r.is_empty() => r,
                            _ => acc_proxy
                                .call("GetLocalizedRoleName", &())
                                .await
                                .unwrap_or_else(|_| "unknown".to_string()),
                        };
                    let mut text_val: String =
                        acc_proxy.get_property("Name").await.unwrap_or_default();

                    // Fall back to `org.a11y.atspi.Text` / `Value` when `Name` is empty (entries, cells, labels).
                    if text_val.trim().is_empty()
                        && let Ok(text_proxy) =
                            Proxy::new(&conn, bus.as_str(), path.as_str(), "org.a11y.atspi.Text")
                                .await
                        && let Ok(t) = text_proxy
                            .call::<_, _, String>("GetText", &(0i32, MAX_TEXT_LABEL_CHARS as i32))
                            .await
                    {
                        text_val = t;
                    }
                    if text_val.trim().is_empty()
                        && let Ok(val_proxy) =
                            Proxy::new(&conn, bus.as_str(), path.as_str(), "org.a11y.atspi.Value")
                                .await
                        && let Ok(v) = val_proxy.get_property::<f64>("CurrentValue").await
                    {
                        text_val = format!("{v}");
                    }

                    if let Ok(comp_proxy) = Proxy::new(
                        &conn,
                        bus.as_str(),
                        path.as_str(),
                        "org.a11y.atspi.Component",
                    )
                    .await
                        && let Ok((x, y, w, h)) = comp_proxy
                            .call::<_, _, (i32, i32, i32, i32)>("GetExtents", &(0u32,))
                            .await
                        && w > 0
                        && h > 0
                        && w < 4000
                        && h < 4000
                    {
                        let cleaned = truncate_label(text_val);
                        results.push(SemanticNode {
                            id: format!("{:x}", results.len() + 1),
                            role,
                            label: if cleaned.is_empty() {
                                None
                            } else {
                                Some(cleaned)
                            },
                            rect: Rect::new(x, y, w as u32, h as u32),
                            enabled,
                            focused,
                            visible,
                        });
                    }
                }

                if depth < max_depth
                    && t0.elapsed() < budget
                    && let Ok(children) = acc_proxy
                        .call::<_, _, Vec<(String, OwnedObjectPath)>>("GetChildren", &())
                        .await
                {
                    for (cbus, cpath) in children.into_iter().take(max_children) {
                        queue.push_back((cbus, cpath, depth + 1));
                    }
                }
            }

            Ok(results)
        })
    }
}

impl SemanticTreeSource for AtSpiSemanticSource {
    fn backend_name(&self) -> &'static str {
        "at-spi2(zbus)"
    }

    fn query_nodes(&mut self) -> Result<Vec<SemanticNode>, String> {
        self.query_inner(None)
    }

    fn query_nodes_focused(&mut self, app_hint: Option<&str>) -> Result<Vec<SemanticNode>, String> {
        self.query_inner(app_hint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_browser_hints_and_truncates_labels() {
        assert!(is_browser_hint(Some("google-chrome")));
        assert!(is_browser_hint(Some("Firefox Nightly")));
        assert!(!is_browser_hint(Some("kitty")));
        assert!(!is_browser_hint(None));

        let long = "a".repeat(MAX_TEXT_LABEL_CHARS + 50);
        let cut = truncate_label(long);
        assert!(cut.ends_with('…'));
        assert_eq!(cut.chars().count(), MAX_TEXT_LABEL_CHARS + 1);
    }
}
