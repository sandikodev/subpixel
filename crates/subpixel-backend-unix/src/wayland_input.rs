use crate::wayland_probe::create_shm_backing;
use std::io::Write;
use std::os::fd::AsFd;
use std::thread;
use std::time::{Duration, Instant};
use subpixel_core::{CoordinateSpace, InputEvent, InputSink, PointerButton};
use wayland_client::protocol::{wl_keyboard::KeyState, wl_pointer, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

/// Minimal valid US-ASCII XKB keymap (evdev keycodes 1..=108).
const MINIMAL_US_KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes "evdev" {
    minimum = 8;
    maximum = 255;
    <ESC> = 9;
    <AE01> = 10; <AE02> = 11; <AE03> = 12; <AE04> = 13; <AE05> = 14;
    <AE06> = 15; <AE07> = 16; <AE08> = 17; <AE09> = 18; <AE10> = 19;
    <AE11> = 20; <AE12> = 21; <BKSP> = 22; <TAB> = 23;
    <AD01> = 24; <AD02> = 25; <AD03> = 26; <AD04> = 27; <AD05> = 28;
    <AD06> = 29; <AD07> = 30; <AD08> = 31; <AD09> = 32; <AD10> = 33;
    <AD11> = 34; <AD12> = 35; <RTRN> = 36; <LCTL> = 37;
    <AC01> = 38; <AC02> = 39; <AC03> = 40; <AC04> = 41; <AC05> = 42;
    <AC06> = 43; <AC07> = 44; <AC08> = 45; <AC09> = 46; <AC10> = 47;
    <AC11> = 48; <TLDE> = 49; <LFSH> = 50; <BKSL> = 51;
    <AB01> = 52; <AB02> = 53; <AB03> = 54; <AB04> = 55; <AB05> = 56;
    <AB06> = 57; <AB07> = 58; <AB08> = 59; <AB09> = 60; <AB10> = 61;
    <RTSH> = 62; <LALT> = 64; <SPCE> = 65; <LWIN> = 133;
    <UP> = 111; <LEFT> = 113; <RGHT> = 114; <DOWN> = 116; <DELE> = 119;
};
xkb_types "complete" {
    virtual_modifiers Alt, Super;
    type "ONE_LEVEL" { modifiers = None; level_name[Level1] = "Any"; };
    type "TWO_LEVEL" { modifiers = Shift; map[Shift] = Level2; level_name[Level1] = "Base"; level_name[Level2] = "Shift"; };
};
xkb_compatibility "complete" {
    interpret Any+AnyOf(all) { action = SetMods(modifiers=modMapMods,clearLocks); };
};
xkb_symbols "pc+us" {
    key <ESC>  { [ Escape ] };
    key <AE01> { [ 1, exclam ] };
    key <AE02> { [ 2, at ] };
    key <AE03> { [ 3, numbersign ] };
    key <AE04> { [ 4, dollar ] };
    key <AE05> { [ 5, percent ] };
    key <AE06> { [ 6, asciicircum ] };
    key <AE07> { [ 7, ampersand ] };
    key <AE08> { [ 8, asterisk ] };
    key <AE09> { [ 9, parenleft ] };
    key <AE10> { [ 0, parenright ] };
    key <AE11> { [ minus, underscore ] };
    key <AE12> { [ equal, plus ] };
    key <BKSP> { [ BackSpace ] };
    key <TAB>  { [ Tab ] };
    key <AD01> { [ q, Q ] };
    key <AD02> { [ w, W ] };
    key <AD03> { [ e, E ] };
    key <AD04> { [ r, R ] };
    key <AD05> { [ t, T ] };
    key <AD06> { [ y, Y ] };
    key <AD07> { [ u, U ] };
    key <AD08> { [ i, I ] };
    key <AD09> { [ o, O ] };
    key <AD10> { [ p, P ] };
    key <AD11> { [ bracketleft, braceleft ] };
    key <AD12> { [ bracketright, braceright ] };
    key <RTRN> { [ Return ] };
    key <LCTL> { [ Control_L ] };
    key <AC01> { [ a, A ] };
    key <AC02> { [ s, S ] };
    key <AC03> { [ d, D ] };
    key <AC04> { [ f, F ] };
    key <AC05> { [ g, G ] };
    key <AC06> { [ h, H ] };
    key <AC07> { [ j, J ] };
    key <AC08> { [ k, K ] };
    key <AC09> { [ l, L ] };
    key <AC10> { [ semicolon, colon ] };
    key <AC11> { [ apostrophe, quotedbl ] };
    key <TLDE> { [ grave, asciitilde ] };
    key <LFSH> { [ Shift_L ] };
    key <BKSL> { [ backslash, bar ] };
    key <AB01> { [ z, Z ] };
    key <AB02> { [ x, X ] };
    key <AB03> { [ c, C ] };
    key <AB04> { [ v, V ] };
    key <AB05> { [ b, B ] };
    key <AB06> { [ n, N ] };
    key <AB07> { [ m, M ] };
    key <AB08> { [ comma, less ] };
    key <AB09> { [ period, greater ] };
    key <AB10> { [ slash, question ] };
    key <RTSH> { [ Shift_R ] };
    key <LALT> { [ Alt_L ] };
    key <SPCE> { [ space ] };
    key <LWIN> { [ Super_L ] };
    key <UP>   { [ Up ] };
    key <LEFT> { [ Left ] };
    key <RGHT> { [ Right ] };
    key <DOWN> { [ Down ] };
    key <DELE> { [ Delete ] };
    modifier_map Shift { <LFSH>, <RTSH> };
    modifier_map Control { <LCTL> };
    modifier_map Mod1 { <LALT> };
    modifier_map Mod4 { <LWIN> };
};
};
"#;

#[derive(Default)]
struct InputGlobals {
    seat: Option<(u32, u32)>,
    vp_mgr: Option<(u32, u32)>,
    vk_mgr: Option<(u32, u32)>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for InputGlobals {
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
        {
            match interface.as_str() {
                "wl_seat" => state.seat = Some((name, version)),
                "zwlr_virtual_pointer_manager_v1" => state.vp_mgr = Some((name, version)),
                "zwp_virtual_keyboard_manager_v1" => state.vk_mgr = Some((name, version)),
                _ => {}
            }
        }
    }
}

struct InputLoopState;

impl Dispatch<wl_registry::WlRegistry, ()> for InputLoopState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for InputLoopState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_seat::WlSeat,
        _event: wl_seat::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for InputLoopState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrVirtualPointerManagerV1,
        _event: <ZwlrVirtualPointerManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrVirtualPointerV1, ()> for InputLoopState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrVirtualPointerV1,
        _event: <ZwlrVirtualPointerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for InputLoopState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpVirtualKeyboardManagerV1,
        _event: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for InputLoopState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpVirtualKeyboardV1,
        _event: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

pub struct WaylandVirtualInputSink {
    conn: Connection,
    queue: EventQueue<InputLoopState>,
    state: InputLoopState,
    pointer: ZwlrVirtualPointerV1,
    keyboard: ZwpVirtualKeyboardV1,
    extent_w: u32,
    extent_h: u32,
    start_time: Instant,
}

// SAFETY: Access is serialized via `&mut self` in `InputSink::send_input`.
unsafe impl Send for WaylandVirtualInputSink {}

impl WaylandVirtualInputSink {
    pub fn connect(extent_w: u32, extent_h: u32) -> Result<Self, String> {
        let conn =
            Connection::connect_to_env().map_err(|e| format!("Wayland connect failed: {e}"))?;
        let display = conn.display();

        let mut probe_q = conn.new_event_queue::<InputGlobals>();
        let probe_qh = probe_q.handle();
        let _reg = display.get_registry(&probe_qh, ());
        let mut globals = InputGlobals::default();
        probe_q
            .roundtrip(&mut globals)
            .map_err(|e| format!("Wayland roundtrip failed: {e}"))?;

        let (seat_name, seat_ver) = globals
            .seat
            .ok_or_else(|| "wl_seat not advertised".to_string())?;
        let (vp_name, vp_ver) = globals
            .vp_mgr
            .ok_or_else(|| "zwlr_virtual_pointer_manager_v1 not advertised".to_string())?;
        let (vk_name, vk_ver) = globals
            .vk_mgr
            .ok_or_else(|| "zwp_virtual_keyboard_manager_v1 not advertised".to_string())?;

        let mut queue = conn.new_event_queue::<InputLoopState>();
        let qh = queue.handle();
        let reg = display.get_registry(&qh, ());

        let seat: wl_seat::WlSeat = reg.bind(seat_name, seat_ver.min(7), &qh, ());
        let vp_mgr: ZwlrVirtualPointerManagerV1 = reg.bind(vp_name, vp_ver.min(2), &qh, ());
        let vk_mgr: ZwpVirtualKeyboardManagerV1 = reg.bind(vk_name, vk_ver.min(1), &qh, ());

        let pointer = vp_mgr.create_virtual_pointer(Some(&seat), &qh, ());
        let keyboard = vk_mgr.create_virtual_keyboard(&seat, &qh, ());

        // Upload XKB US keymap to compositor
        let keymap_bytes = MINIMAL_US_KEYMAP.as_bytes();
        let (mut file, _) = create_shm_backing(keymap_bytes.len() + 1)?;
        file.write_all(keymap_bytes)
            .map_err(|e| format!("Keymap write failed: {e}"))?;
        file.write_all(&[0])
            .map_err(|e| format!("Keymap NUL write failed: {e}"))?;
        keyboard.keymap(1, file.as_fd(), (keymap_bytes.len() + 1) as u32);

        let mut state = InputLoopState;
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Virtual input init roundtrip failed: {e}"))?;

        Ok(Self {
            conn,
            queue,
            state,
            pointer,
            keyboard,
            extent_w: extent_w.max(1),
            extent_h: extent_h.max(1),
            start_time: Instant::now(),
        })
    }

    #[inline]
    fn time_ms(&self) -> u32 {
        self.start_time.elapsed().as_millis() as u32
    }

    fn flush_sync(&mut self) -> Result<(), String> {
        self.conn
            .flush()
            .map_err(|e| format!("Wayland flush failed: {e}"))?;
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|e| format!("Wayland input roundtrip failed: {e}"))?;
        Ok(())
    }
}

impl InputSink for WaylandVirtualInputSink {
    fn backend_name(&self) -> &'static str {
        "wlr-virtual-pointer+keyboard"
    }

    fn coordinate_space(&self) -> CoordinateSpace {
        CoordinateSpace::LogicalOutput
    }

    fn send_input(&mut self, event: InputEvent) -> Result<(), String> {
        let t = self.time_ms();
        match event {
            InputEvent::PointerMoveAbs { x, y } => {
                let cx = x.clamp(0, self.extent_w as i32) as u32;
                let cy = y.clamp(0, self.extent_h as i32) as u32;
                self.pointer
                    .motion_absolute(t, cx, cy, self.extent_w, self.extent_h);
                self.pointer.frame();
                self.flush_sync()
            }
            InputEvent::PointerButton { button, pressed } => {
                let code = match button {
                    PointerButton::Left => BTN_LEFT,
                    PointerButton::Right => BTN_RIGHT,
                    PointerButton::Middle => BTN_MIDDLE,
                };
                let state = if pressed {
                    wl_pointer::ButtonState::Pressed
                } else {
                    wl_pointer::ButtonState::Released
                };
                self.pointer.button(t, code, state);
                self.pointer.frame();
                self.flush_sync()
            }
            InputEvent::PointerScroll { dx, dy } => {
                if dy != 0 {
                    self.pointer
                        .axis(t, wl_pointer::Axis::VerticalScroll, (dy as f64) * 15.0);
                }
                if dx != 0 {
                    self.pointer
                        .axis(t, wl_pointer::Axis::HorizontalScroll, (dx as f64) * 15.0);
                }
                self.pointer.frame();
                self.flush_sync()
            }
            InputEvent::KeyCode { code, pressed } => {
                let st = if pressed {
                    KeyState::Pressed.into()
                } else {
                    KeyState::Released.into()
                };
                self.keyboard.key(t, code, st);
                self.flush_sync()
            }
            InputEvent::TypeText(text) => {
                let mut skipped_non_ascii = 0usize;
                for ch in text.chars() {
                    if let Some((evdev_code, shift)) = char_to_evdev(ch) {
                        if shift {
                            self.keyboard.modifiers(1, 0, 0, 0);
                        }
                        let ts = self.time_ms();
                        self.keyboard.key(ts, evdev_code, KeyState::Pressed.into());
                        self.keyboard
                            .key(ts + 2, evdev_code, KeyState::Released.into());
                        if shift {
                            self.keyboard.modifiers(0, 0, 0, 0);
                        }
                        let _ = self.conn.flush();
                        thread::sleep(Duration::from_millis(2));
                    } else {
                        skipped_non_ascii += 1;
                    }
                }
                self.flush_sync()?;
                if skipped_non_ascii > 0 {
                    eprintln!(
                        "subpixel-mcp warning: TypeText skipped {skipped_non_ascii} non-ASCII character(s) unsupported by US evdev keymap"
                    );
                }
                Ok(())
            }
        }
    }
}

/// Resolve common named keys (`Return`, `Tab`, `Escape`, `BackSpace`, `Space`, `Up`..) to Linux evdev keycodes.
pub fn named_key_to_evdev(name: &str) -> Option<u32> {
    match name.to_ascii_lowercase().as_str() {
        "esc" | "escape" => Some(1),
        "backspace" | "bksp" => Some(14),
        "tab" => Some(15),
        "return" | "enter" => Some(28),
        "ctrl" | "control" | "ctrl_l" => Some(29),
        "shift" | "shift_l" => Some(42),
        "alt" | "alt_l" => Some(56),
        "space" => Some(57),
        "up" => Some(103),
        "left" => Some(105),
        "right" => Some(106),
        "down" => Some(108),
        "delete" | "del" => Some(111),
        "super" | "meta" | "logo" => Some(125),
        s if s.len() == 1 => char_to_evdev(s.chars().next()?).map(|(c, _)| c),
        _ => None,
    }
}

/// Map US-ASCII character to `(linux_evdev_keycode, needs_shift)`.
/// Note: Wayland `zwp_virtual_keyboard_v1.key` takes Linux evdev keycodes (XKB adds +8 internally).
pub fn char_to_evdev(ch: char) -> Option<(u32, bool)> {
    Some(match ch {
        '1' => (2, false),
        '!' => (2, true),
        '2' => (3, false),
        '@' => (3, true),
        '3' => (4, false),
        '#' => (4, true),
        '4' => (5, false),
        '$' => (5, true),
        '5' => (6, false),
        '%' => (6, true),
        '6' => (7, false),
        '^' => (7, true),
        '7' => (8, false),
        '&' => (8, true),
        '8' => (9, false),
        '*' => (9, true),
        '9' => (10, false),
        '(' => (10, true),
        '0' => (11, false),
        ')' => (11, true),
        '-' => (12, false),
        '_' => (12, true),
        '=' => (13, false),
        '+' => (13, true),
        '\t' => (15, false),
        'q' => (16, false),
        'Q' => (16, true),
        'w' => (17, false),
        'W' => (17, true),
        'e' => (18, false),
        'E' => (18, true),
        'r' => (19, false),
        'R' => (19, true),
        't' => (20, false),
        'T' => (20, true),
        'y' => (21, false),
        'Y' => (21, true),
        'u' => (22, false),
        'U' => (22, true),
        'i' => (23, false),
        'I' => (23, true),
        'o' => (24, false),
        'O' => (24, true),
        'p' => (25, false),
        'P' => (25, true),
        '[' => (26, false),
        '{' => (26, true),
        ']' => (27, false),
        '}' => (27, true),
        '\n' | '\r' => (28, false),
        'a' => (30, false),
        'A' => (30, true),
        's' => (31, false),
        'S' => (31, true),
        'd' => (32, false),
        'D' => (32, true),
        'f' => (33, false),
        'F' => (33, true),
        'g' => (34, false),
        'G' => (34, true),
        'h' => (35, false),
        'H' => (35, true),
        'j' => (36, false),
        'J' => (36, true),
        'k' => (37, false),
        'K' => (37, true),
        'l' => (38, false),
        'L' => (38, true),
        ';' => (39, false),
        ':' => (39, true),
        '\'' => (40, false),
        '"' => (40, true),
        '`' => (41, false),
        '~' => (41, true),
        '\\' => (43, false),
        '|' => (43, true),
        'z' => (44, false),
        'Z' => (44, true),
        'x' => (45, false),
        'X' => (45, true),
        'c' => (46, false),
        'C' => (46, true),
        'v' => (47, false),
        'V' => (47, true),
        'b' => (48, false),
        'B' => (48, true),
        'n' => (49, false),
        'N' => (49, true),
        'm' => (50, false),
        'M' => (50, true),
        ',' => (51, false),
        '<' => (51, true),
        '.' => (52, false),
        '>' => (52, true),
        '/' => (53, false),
        '?' => (53, true),
        ' ' => (57, false),
        _ => return None,
    })
}
