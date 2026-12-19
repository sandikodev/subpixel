use std::collections::HashMap;
use subpixel_core::{Rect, WindowInfo, WindowTreeSource};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, EVT_TOPLEVEL_OPCODE, ZwlrForeignToplevelManagerV1},
};

#[derive(Debug, Clone, Default)]
struct ToplevelEntry {
    app_id: Option<String>,
    title: Option<String>,
    maximized: bool,
    minimized: bool,
    activated: bool,
    fullscreen: bool,
}

#[derive(Default)]
struct ToplevelState {
    manager_global: Option<(u32, u32)>,
    entries: HashMap<u32, ToplevelEntry>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for ToplevelState {
    fn event(
        state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface == "zwlr_foreign_toplevel_manager_v1"
        {
            state.manager_global = Some((name, version));
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for ToplevelState {
    fn event(
        state: &mut Self,
        _proxy: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            state
                .entries
                .insert(toplevel.id().protocol_id(), ToplevelEntry::default());
        }
    }

    event_created_child!(ToplevelState, ZwlrForeignToplevelManagerV1, [
        EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ())
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for ToplevelState {
    fn event(
        state: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let id = proxy.id().protocol_id();
        match event {
            zwlr_foreign_toplevel_handle_v1::Event::Title { title } => {
                if let Some(entry) = state.entries.get_mut(&id) {
                    entry.title = Some(title);
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                if let Some(entry) = state.entries.get_mut(&id) {
                    entry.app_id = if app_id.is_empty() {
                        None
                    } else {
                        Some(app_id)
                    };
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::State { state: raw_bytes } => {
                if let Some(entry) = state.entries.get_mut(&id) {
                    let states: Vec<u32> = raw_bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| u32::from_ne_bytes(*c))
                        .collect();
                    entry.maximized = states.contains(&0);
                    entry.minimized = states.contains(&1);
                    entry.activated = states.contains(&2);
                    entry.fullscreen = states.contains(&3);
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Closed => {
                state.entries.remove(&id);
            }
            _ => {}
        }
    }
}

/// Generic Wayland compositor `WindowTreeSource` using `zwlr_foreign_toplevel_manager_v1`.
/// Provides active `app_id`, `title`, and focus state across Sway, Hyprland, Labwc, River, and Wayfire.
pub struct WlrForeignToplevelWindowTree {
    _conn: Connection,
    _manager: ZwlrForeignToplevelManagerV1,
    event_queue: EventQueue<ToplevelState>,
    state: ToplevelState,
    output_bounds: Rect,
}

impl WlrForeignToplevelWindowTree {
    pub fn connect(output_bounds: Rect) -> Result<Self, String> {
        let conn = Connection::connect_to_env()
            .map_err(|e| format!("Wayland connect failed for foreign-toplevel: {e}"))?;
        let display = conn.display();
        let mut event_queue = conn.new_event_queue();
        let qh = event_queue.handle();
        let mut state = ToplevelState::default();

        let registry = display.get_registry(&qh, ());
        event_queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Wayland registry roundtrip failed: {e}"))?;

        let (name, version) = state.manager_global.ok_or_else(|| {
            "Compositor does not advertise zwlr_foreign_toplevel_manager_v1".to_string()
        })?;
        let manager: ZwlrForeignToplevelManagerV1 = registry.bind(name, version.min(3), &qh, ());

        event_queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Wayland toplevel enumeration roundtrip failed: {e}"))?;
        let _ = event_queue.roundtrip(&mut state);

        Ok(Self {
            _conn: conn,
            _manager: manager,
            event_queue,
            state,
            output_bounds,
        })
    }
}

impl WindowTreeSource for WlrForeignToplevelWindowTree {
    fn backend_name(&self) -> &'static str {
        "wlr-foreign-toplevel"
    }

    fn list_windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        let _ = self.event_queue.roundtrip(&mut self.state);
        Ok(self
            .state
            .entries
            .iter()
            .filter(|(_, e)| !e.minimized && (e.app_id.is_some() || e.title.is_some()))
            .map(|(id, e)| WindowInfo {
                id: format!("wlr_{id}"),
                app_id: e.app_id.clone(),
                title: e.title.clone(),
                rect: self.output_bounds,
                focused: e.activated,
                is_overlay: false,
            })
            .collect())
    }
}
