#!/usr/bin/env python3
"""Real End-to-End Closed-Loop Test for `subpixel-mcp` inside isolated headless Sway."""

import json
import os
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BIN_MCP = os.environ.get(
    "SUBPIXEL_MCP_BIN",
    str(Path(__file__).resolve().parents[3] / "target/release/subpixel-mcp"),
)

GTK_APP_CODE = r"""
import json, sys, gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk

state_file = sys.argv[1]
clicks = 0

css = Gtk.CssProvider()
css.load_from_data(b'''
window { background-color: #111622; }
button { background: #ff6b4a; color: #07090e; font-size: 22px; font-weight: bold; padding: 18px 28px; border-radius: 6px; }
button.clicked { background: #2dd4bf; color: #07090e; }
entry { background: #1e293b; color: #f8fafc; font-size: 20px; padding: 12px; border: 2px solid #38bdf8; }
label { color: #e2e8f0; font-size: 18px; }
''')
Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)

win = Gtk.Window(title="Subpixel E2E Test App")
win.set_default_size(900, 600)
win.connect("destroy", Gtk.main_quit)

box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=28)
box.set_margin_top(60)
box.set_margin_bottom(60)
box.set_margin_start(80)
box.set_margin_end(80)

btn = Gtk.Button(label="SUBMIT ACTION")
entry = Gtk.Entry()
entry.set_placeholder_text("Type target text here...")
lbl = Gtk.Label(label="Status: IDLE")

def dump_state():
    data = {
        "clicks": clicks,
        "button_label": btn.get_label(),
        "entry_text": entry.get_text(),
        "label": lbl.get_text(),
    }
    with open(state_file, "w") as f:
        json.dump(data, f)

def on_click(_w):
    global clicks
    clicks += 1
    btn.set_label(f"ACTIVATED #{clicks}")
    btn.get_style_context().add_class("clicked")
    lbl.set_text(f"Status: CLICKED ({clicks})")
    dump_state()

def on_changed(_w):
    dump_state()

btn.connect("clicked", on_click)
entry.connect("changed", on_changed)

box.pack_start(btn, False, False, 0)
box.pack_start(entry, False, False, 0)
box.pack_start(lbl, False, False, 0)
win.add(box)
win.show_all()
dump_state()
Gtk.main()
"""


def rpc_call(proc, req_id, method, params=None):
    msg = {"jsonrpc": "2.0", "id": req_id, "method": method}
    if params is not None:
        msg["params"] = params
    line = json.dumps(msg) + "\n"
    proc.stdin.write(line)
    proc.stdin.flush()
    resp_line = proc.stdout.readline()
    if not resp_line:
        stderr_tail = proc.stderr.read()
        raise RuntimeError(f"subpixel-mcp EOF on {method}. stderr:\n{stderr_tail}")
    return json.loads(resp_line)


def call_tool(proc, req_id, name, arguments):
    resp = rpc_call(proc, req_id, "tools/call", {"name": name, "arguments": arguments})
    if "error" in resp:
        raise RuntimeError(f"RPC error for {name}: {resp['error']}")
    res = resp["result"]
    if res.get("isError"):
        raise RuntimeError(f"Tool error for {name}: {res}")
    return res["structuredContent"]


def main():
    with tempfile.TemporaryDirectory(prefix="subpixel-e2e-") as tmp:
        tmp_path = Path(tmp)
        runtime_dir = tmp_path / "run"
        runtime_dir.mkdir(mode=0o700)
        sway_cfg = tmp_path / "sway.conf"
        sway_sock = runtime_dir / "sway-ipc.sock"
        state_file = tmp_path / "gtk_state.json"
        app_script = tmp_path / "gtk_app.py"
        transitions_file = tmp_path / "transitions.jsonl"

        app_script.write_text(GTK_APP_CODE)
        sway_cfg.write_text(
            "output HEADLESS-1 resolution 1366x768 position 0,0\n"
            "default_border none\n"
            f"exec python3 {app_script} {state_file}\n"
        )

        env = os.environ.copy()
        env["XDG_RUNTIME_DIR"] = str(runtime_dir)
        env["WLR_BACKENDS"] = "headless"
        env["WLR_LIBINPUT_NO_DEVICES"] = "1"
        env["SWAYSOCK"] = str(sway_sock)
        env["GDK_BACKEND"] = "wayland"
        # Isolate from user's main Wayland/Sway/AT-SPI session
        env.pop("WAYLAND_DISPLAY", None)
        env.pop("DISPLAY", None)
        env["NO_AT_BRIDGE"] = "1"

        sway_proc = subprocess.Popen(
            ["sway", "-c", str(sway_cfg)],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )

        try:
            # Wait for headless Sway IPC + wayland-0/1 + GTK app startup
            deadline = time.time() + 10.0
            wayland_sock = None
            while time.time() < deadline:
                socks = sorted(
                    p.name for p in runtime_dir.iterdir()
                    if p.name.startswith("wayland-") and not p.name.endswith(".lock")
                )
                if socks and sway_sock.exists() and state_file.exists():
                    wayland_sock = socks[0]
                    break
                time.sleep(0.15)

            if not wayland_sock:
                raise RuntimeError("Headless Sway or GTK test app failed to start in time")

            time.sleep(0.5)  # allow first GTK frame commit
            env["WAYLAND_DISPLAY"] = wayland_sock
            # Isolate D-Bus too so we verify pure-byte + swayipc graceful degradation mode cleanly
            env["DBUS_SESSION_BUS_ADDRESS"] = "unix:path=/nonexistent"

            mcp_proc = subprocess.Popen(
                [BIN_MCP, "--record-transitions", str(transitions_file)],
                env=env,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )

            try:
                rid = 1
                init_res = rpc_call(mcp_proc, rid, "initialize", {"protocolVersion": "2024-11-05"})
                rid += 1
                assert init_res["result"]["serverInfo"]["name"] == "subpixel-mcp"

                tools_res = rpc_call(mcp_proc, rid, "tools/list")
                rid += 1
                tool_names = [t["name"] for t in tools_res["result"]["tools"]]
                assert "screen_observe" in tool_names and "input_pointer" in tool_names

                cap_res = rpc_call(mcp_proc, rid, "resources/read", {"uri": "subpixel://telemetry/capabilities"})
                rid += 1
                caps = json.loads(cap_res["result"]["contents"][0]["text"])
                print("1. Capabilities:", json.dumps({"level": caps["level"], "frame": caps["frame_backend"], "input": caps["input_backend"], "window": caps["window_tree_backend"]}))
                assert caps["level"] == "VisualAndWindow"

                obs = call_tool(mcp_proc, rid, "screen_observe", {"scope": "focused", "include_byte_boxes": True, "max_nodes": 32})
                rid += 1
                ussg = obs["ussg"]
                print(f"2. Initial USSG: frame={ussg['frame_seq']}, active={ussg['active_window']['title']}, nodes={len(ussg['nodes'])}")
                for n in ussg["nodes"]:
                    print("   node:", n["uid"], n["rect"], "center=", n["center"], "conf=", round(n["confidence"], 2))

                # Pick distinct visual regions: button (y < 130) and entry (130 <= y < 220)
                sorted_nodes = sorted(ussg["nodes"], key=lambda n: (n["rect"]["y"], -n["rect"]["width"]))
                btn_node = next(n for n in sorted_nodes if n["rect"]["y"] < 130)
                entry_node = next(n for n in sorted_nodes if 130 <= n["rect"]["y"] < 230)

                # Test JEPA action_predict ranking
                pred = call_tool(mcp_proc, rid, "action_predict", {
                    "candidate_actions": [
                        {"action_id": "click_btn", "kind": "click", "x": btn_node["center"][0], "y": btn_node["center"][1], "target_uid": btn_node["uid"]},
                        {"action_id": "click_empty", "kind": "click", "x": 1200, "y": 700},
                    ]
                })
                rid += 1
                print("3. JEPA action_predict:", json.dumps(pred["ranked_actions"]))
                assert pred["ranked_actions"][0]["action_id"] == "click_btn"

                # Test real closed-loop click on empty background (2 clicks: 1st settles window pointer-enter/focus, 2nd must be pure no_effect)
                _ = call_tool(mcp_proc, rid, "input_pointer", {"kind": "move", "x": 1250, "y": 700, "verify": True})
                rid += 1
                empty_res = call_tool(mcp_proc, rid, "input_pointer", {"kind": "click", "x": 1250, "y": 700, "verify": True})
                rid += 1
                print("4. Click empty space:", json.dumps({
                    "status": empty_res["status"],
                    "verify_ms": round(empty_res["verify_ms"], 1),
                    "dirty_tiles": empty_res["evaluation"]["dirty_tiles_count"],
                    "target_region_changed": empty_res["evaluation"]["target_region_changed"],
                }))
                assert empty_res["status"] == "no_effect", f"Expected no_effect on empty background, got {empty_res}"

                # Test real closed-loop click on GTK button
                click_res = call_tool(mcp_proc, rid, "input_pointer", {
                    "kind": "click",
                    "x": btn_node["center"][0],
                    "y": btn_node["center"][1],
                    "verify": True,
                })
                rid += 1
                gtk_after_click = json.loads(state_file.read_text())
                print("5. Click GTK button:", json.dumps({
                    "mcp_status": click_res["status"],
                    "verify_ms": round(click_res["verify_ms"], 1),
                    "target_region_changed": click_res["evaluation"]["target_region_changed"],
                    "gtk_state": gtk_after_click,
                }))
                assert gtk_after_click["clicks"] == 1, f"GTK button did not receive click! state={gtk_after_click}"
                assert click_res["status"] == "state_changed"
                assert click_res["evaluation"]["target_region_changed"] is True

                # Click GTK entry & type real text via virtual-keyboard
                focus_entry = call_tool(mcp_proc, rid, "input_pointer", {
                    "kind": "click",
                    "x": entry_node["center"][0],
                    "y": entry_node["center"][1],
                    "verify": True,
                })
                rid += 1
                type_res = call_tool(mcp_proc, rid, "input_keyboard", {
                    "kind": "type",
                    "text": "hello subpixel",
                    "verify": True,
                })
                rid += 1
                gtk_after_type = json.loads(state_file.read_text())
                print("6. Type into GTK entry:", json.dumps({
                    "mcp_status": type_res["status"],
                    "verify_ms": round(type_res["verify_ms"], 1),
                    "gtk_state": gtk_after_type,
                }))
                assert gtk_after_type["entry_text"] == "hello subpixel", f"Entry text mismatch: {gtk_after_type}"
                assert type_res["status"] == "state_changed"

                # Test OutOfBounds guardrail
                oob_res = call_tool(mcp_proc, rid, "input_pointer", {"kind": "click", "x": 5000, "y": 5000, "verify": True})
                rid += 1
                print("7. Guardrail OOB:", json.dumps(oob_res))
                assert oob_res["status"] == "blocked_by_guardrail"

                # Test SIGUSR1 hardware kill-switch
                os.kill(mcp_proc.pid, signal.SIGUSR1)
                time.sleep(0.08)
                ks_res = call_tool(mcp_proc, rid, "input_pointer", {"kind": "click", "x": btn_node["center"][0], "y": btn_node["center"][1], "verify": True})
                rid += 1
                print("8. Guardrail SIGUSR1 kill-switch:", json.dumps(ks_res))
                assert ks_res["status"] == "blocked_by_guardrail"
                assert ks_res["guardrail"] == "KillSwitchEngaged"

                # Check recorded JEPA transitions JSONL
                lines = [json.loads(l) for l in transitions_file.read_text().splitlines() if l.strip()]
                print(f"9. Recorded {len(lines)} JEPA transition records cleanly!")
                assert len(lines) >= 4

                print("\nALL LIVE HEADLESS SWAY + GTK3 + SUBPIXEL-MCP E2E TESTS PASSED!")

            finally:
                mcp_proc.terminate()
                mcp_proc.wait(timeout=3)
        finally:
            sway_proc.terminate()
            sway_proc.wait(timeout=3)


if __name__ == "__main__":
    main()
