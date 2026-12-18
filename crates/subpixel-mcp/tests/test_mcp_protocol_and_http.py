#!/usr/bin/env python3
"""Verify MCP protocol negotiation, 9 tools/4 resources, CLI doctor/setup, and Streamable HTTP + Bearer auth inside headless Sway."""

import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

BIN_MCP = os.environ.get(
    "SUBPIXEL_MCP_BIN",
    str(Path(__file__).resolve().parents[3] / "target/release/subpixel-mcp"),
)


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def http_req(url, method="GET", body=None, headers=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    if body is not None:
        req.add_header("Content-Type", "application/json")
    for k, v in (headers or {}).items():
        req.add_header(k, v)
    try:
        with urllib.request.urlopen(req, timeout=5) as r:
            raw = r.read().decode()
            return r.status, dict(r.headers), (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        return e.code, dict(e.headers), (json.loads(raw) if raw else None)


def rpc(proc, req_id, method, params=None):
    msg = {"jsonrpc": "2.0", "method": method}
    if req_id is not None:
        msg["id"] = req_id
    if params is not None:
        msg["params"] = params
    proc.stdin.write(json.dumps(msg) + "\n")
    proc.stdin.flush()
    if req_id is None:
        return None
    line = proc.stdout.readline()
    if not line:
        raise RuntimeError(f"EOF waiting for {method}: {proc.stderr.read()}")
    return json.loads(line)


def main():
    if not Path(BIN_MCP).exists():
        print(f"Missing binary: {BIN_MCP}", file=sys.stderr)
        sys.exit(2)
    if not shutil.which("sway"):
        print("sway not found", file=sys.stderr)
        sys.exit(2)

    with tempfile.TemporaryDirectory(prefix="subpixel_proto_") as tmp:
        tmp_path = Path(tmp)
        env = os.environ.copy()
        env["XDG_RUNTIME_DIR"] = tmp
        env["WLR_BACKENDS"] = "headless"
        env["WLR_LIBINPUT_NO_DEVICES"] = "1"
        env["XDG_CONFIG_HOME"] = tmp
        env.pop("DISPLAY", None)
        env.pop("WAYLAND_DISPLAY", None)
        env.pop("SWAYSOCK", None)

        sway_cfg = tmp_path / "sway.cfg"
        sway_cfg.write_text("output HEADLESS-1 resolution 1024x600 scale 1\n")

        sway_proc = subprocess.Popen(
            ["sway", "-c", str(sway_cfg)],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        http_proc = None
        mcp_proc = None
        try:
            sock_path = None
            wl_disp = None
            for _ in range(50):
                socks = list(tmp_path.glob("sway-ipc.*.sock"))
                wls = [p.name for p in tmp_path.glob("wayland-*") if not p.name.endswith(".lock")]
                if socks and wls:
                    sock_path = str(socks[0])
                    wl_disp = sorted(wls)[0]
                    break
                time.sleep(0.1)
            assert sock_path and wl_disp, "Headless Sway did not start in time"
            env["SWAYSOCK"] = sock_path
            env["WAYLAND_DISPLAY"] = wl_disp

            # 1. Verify CLI `doctor --json` and `setup`
            doc_out = subprocess.check_output([BIN_MCP, "doctor", "--json"], env=env, text=True)
            doc_json = json.loads(doc_out)
            assert doc_json["ok"] is True, doc_json
            assert doc_json["sample_observe"]["ok"] is True, doc_json
            print("1. CLI doctor --json: OK", doc_json["capabilities"]["manifest"]["level"])

            setup_out = subprocess.check_output(
                [BIN_MCP, "setup", "--client", "all", "--bin", BIN_MCP], env=env, text=True
            )
            assert "agy mcp add subpixel" in setup_out
            assert "codex mcp add subpixel" in setup_out
            assert '"mcpServers"' in setup_out
            print("2. CLI setup snippets: OK")

            # 2. Verify stdio full MCP protocol surface
            mcp_proc = subprocess.Popen(
                [BIN_MCP, "serve", "--transport", "stdio"],
                env=env,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            init = rpc(mcp_proc, 1, "initialize", {"protocolVersion": "2025-03-26"})["result"]
            assert init["protocolVersion"] == "2025-03-26", init
            assert "instructions" in init
            rpc(mcp_proc, None, "notifications/initialized")  # must emit NO line
            assert rpc(mcp_proc, 2, "ping")["result"] == {}
            assert rpc(mcp_proc, 3, "prompts/list")["result"]["prompts"] == []
            assert rpc(mcp_proc, 4, "resources/templates/list")["result"]["resourceTemplates"] == []

            tools = rpc(mcp_proc, 5, "tools/list")["result"]["tools"]
            names = {t["name"] for t in tools}
            assert len(tools) == 9 and "screen_capabilities" in names, names
            for t in tools:
                assert "annotations" in t, t

            res_list = rpc(mcp_proc, 6, "resources/list")["result"]["resources"]
            assert len(res_list) == 4
            caps_res = rpc(
                mcp_proc, 7, "resources/read", {"uri": "subpixel://telemetry/capabilities"}
            )["result"]["contents"][0]
            assert caps_res["mimeType"] == "application/json"

            cap_tool = rpc(
                mcp_proc,
                8,
                "tools/call",
                {"name": "screen_capabilities", "arguments": {}},
            )["result"]
            assert cap_tool["isError"] is False
            print("3. stdio MCP 2025-03-26 + 9 tools + 4 resources + notifications: OK")
            mcp_proc.terminate()
            mcp_proc.wait(timeout=3)
            mcp_proc = None

            # 3. Verify Streamable HTTP + Bearer Token + 202 Accepted + Mcp-Session-Id + /healthz
            port = free_port()
            token = "test-bearer-token-991"
            http_proc = subprocess.Popen(
                [
                    BIN_MCP,
                    "serve",
                    "--transport",
                    "streamable-http",
                    "--listen",
                    f"127.0.0.1:{port}",
                    "--token",
                    token,
                ],
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )

            base = f"http://127.0.0.1:{port}"
            for _ in range(40):
                try:
                    st, hdrs, body = http_req(f"{base}/healthz")
                    if st == 200:
                        break
                except Exception:
                    time.sleep(0.1)
            else:
                raise RuntimeError("HTTP server did not come up")

            assert st == 200 and body["ok"] is True
            # Unauthorized POST must return 401
            st_unauth, _, _ = http_req(
                f"{base}/mcp",
                method="POST",
                body={"jsonrpc": "2.0", "id": 1, "method": "ping"},
            )
            assert st_unauth == 401, f"Expected 401, got {st_unauth}"

            # Authorized initialize + notification 202 + screen_capabilities
            auth = {"Authorization": f"Bearer {token}"}
            st_init, hdr_init, r_init = http_req(
                f"{base}/mcp",
                method="POST",
                body={"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}},
                headers=auth,
            )
            assert st_init == 200 and r_init["result"]["protocolVersion"] == "2024-11-05"
            assert any(k.lower() == "mcp-session-id" for k in hdr_init)

            st_notif, _, _ = http_req(
                f"{base}/mcp",
                method="POST",
                body={"jsonrpc": "2.0", "method": "notifications/initialized"},
                headers=auth,
            )
            assert st_notif == 202, f"Expected 202 Accepted on notification, got {st_notif}"

            st_call, _, r_call = http_req(
                f"{base}/mcp",
                method="POST",
                body={
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "tools/call",
                    "params": {"name": "screen_observe", "arguments": {"scope": "focused"}},
                },
                headers=auth,
            )
            assert st_call == 200 and r_call["result"]["isError"] is False
            print("4. Streamable HTTP + Bearer auth (401/200/202) + /healthz: OK")
            print("\nALL MCP PROTOCOL & HTTP HARNESS COMPATIBILITY TESTS PASSED!")
        finally:
            for p in (mcp_proc, http_proc, sway_proc):
                if p and p.poll() is None:
                    p.terminate()
                    try:
                        p.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        p.kill()


if __name__ == "__main__":
    main()
