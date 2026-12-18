use std::collections::VecDeque;
use std::env;
use std::time::{Duration, Instant};
use subpixel_core::{Rect, SemanticNode, SemanticTreeSource};
use zbus::{Connection, OwnedObjectPath, Proxy, block_on};

const MAX_AST_NODES: usize = 48;
const MAX_AST_DEPTH: usize = 7;
const MAX_QUERY_BUDGET_MS: u64 = 18;

/// Discover the isolated AT-SPI2 accessibility bus address via the user D-Bus session.
pub fn discover_atspi_bus_address() -> Result<String, String> {
    block_on(async {
        let conn = if env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() {
            Connection::session()
                .await
                .map_err(|e| format!("Session D-Bus connection failed: {e}"))?
        } else {
            let runtime =
                env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/run/user/1000".to_string());
            let addr = format!("unix:path={runtime}/bus");
            zbus::connection::Builder::address(addr.as_str())
                .build()
                .await
                .map_err(|e| format!("Invalid session D-Bus addr {addr}: {e}"))?
        };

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
        let hint_lc = app_hint.map(|s| s.to_ascii_lowercase());
        block_on(async move {
            let t0 = Instant::now();
            let budget = Duration::from_millis(MAX_QUERY_BUDGET_MS);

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
                if results.len() >= MAX_AST_NODES || depth > MAX_AST_DEPTH || t0.elapsed() >= budget
                {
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
                    let role: String = acc_proxy
                        .call("GetLocalizedRoleName", &())
                        .await
                        .unwrap_or_else(|_| "unknown".to_string());
                    let name: String = acc_proxy.get_property("Name").await.unwrap_or_default();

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
                        results.push(SemanticNode {
                            id: format!("{:x}", results.len() + 1),
                            role,
                            label: if name.is_empty() { None } else { Some(name) },
                            rect: Rect::new(x, y, w as u32, h as u32),
                            enabled,
                            focused,
                            visible,
                        });
                    }
                }

                if depth < MAX_AST_DEPTH
                    && t0.elapsed() < budget
                    && let Ok(children) = acc_proxy
                        .call::<_, _, Vec<(String, OwnedObjectPath)>>("GetChildren", &())
                        .await
                {
                    for (cbus, cpath) in children.into_iter().take(24) {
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
