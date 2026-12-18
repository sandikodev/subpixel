mod engine;
mod mcp;

use engine::SubpixelEngine;
use mcp::handle_jsonrpc_request;
use serde_json::{Value, json};
use std::env;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static KILL_FLAG: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sigusr1(_sig: libc::c_int) {
    KILL_FLAG.store(true, Ordering::Relaxed);
}

fn install_sigusr1_kill_switch(mirror: Arc<AtomicBool>) {
    // SAFETY: Async-signal-safe handler sets a static AtomicBool.
    unsafe {
        libc::signal(
            libc::SIGUSR1,
            handle_sigusr1 as *const () as libc::sighandler_t,
        );
    }
    std::thread::spawn(move || {
        loop {
            if KILL_FLAG.load(Ordering::Relaxed) {
                mirror.store(true, Ordering::Relaxed);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
}

#[derive(Debug, PartialEq, Eq)]
enum CommandMode {
    Serve {
        transport: String,
        listen_addr: String,
        allow_remote: bool,
        auth_token: Option<String>,
        record_path: Option<PathBuf>,
    },
    Doctor {
        json_output: bool,
    },
    Setup {
        client: String,
        bin_path: Option<String>,
    },
    Observe {
        scope: String,
        max_nodes: usize,
    },
    Version,
    Help,
}

fn parse_cli_args<I>(args: I) -> Result<CommandMode, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter().peekable();
    let subcmd = match iter.peek().map(|s| s.as_str()) {
        Some("doctor") => {
            iter.next();
            "doctor"
        }
        Some("setup") => {
            iter.next();
            "setup"
        }
        Some("observe") => {
            iter.next();
            "observe"
        }
        Some("serve") => {
            iter.next();
            "serve"
        }
        Some("version") | Some("--version") | Some("-V") => return Ok(CommandMode::Version),
        Some("help") | Some("--help") | Some("-h") => return Ok(CommandMode::Help),
        _ => "serve",
    };

    match subcmd {
        "doctor" => {
            let mut json_output = false;
            for arg in iter {
                match arg.as_str() {
                    "--json" => json_output = true,
                    "--help" | "-h" => return Ok(CommandMode::Help),
                    other => return Err(format!("Unknown doctor argument: {other}")),
                }
            }
            Ok(CommandMode::Doctor { json_output })
        }
        "setup" => {
            let mut client = "all".to_string();
            let mut bin_path = None;
            while let Some(arg) = iter.next() {
                match arg.as_str() {
                    "--client" => {
                        client = iter
                            .next()
                            .ok_or_else(|| "Missing value for --client".to_string())?;
                    }
                    "--bin" => {
                        bin_path = Some(
                            iter.next()
                                .ok_or_else(|| "Missing value for --bin".to_string())?,
                        );
                    }
                    "--help" | "-h" => return Ok(CommandMode::Help),
                    other => return Err(format!("Unknown setup argument: {other}")),
                }
            }
            Ok(CommandMode::Setup { client, bin_path })
        }
        "observe" => {
            let mut scope = "focused".to_string();
            let mut max_nodes = 48usize;
            while let Some(arg) = iter.next() {
                match arg.as_str() {
                    "--scope" => {
                        scope = iter
                            .next()
                            .ok_or_else(|| "Missing value for --scope".to_string())?;
                    }
                    "--max-nodes" => {
                        let raw = iter
                            .next()
                            .ok_or_else(|| "Missing value for --max-nodes".to_string())?;
                        max_nodes = raw
                            .parse::<usize>()
                            .map_err(|_| format!("Invalid --max-nodes: {raw}"))?;
                    }
                    "--help" | "-h" => return Ok(CommandMode::Help),
                    other => return Err(format!("Unknown observe argument: {other}")),
                }
            }
            Ok(CommandMode::Observe { scope, max_nodes })
        }
        _ => {
            let mut transport = "stdio".to_string();
            let mut listen_addr = "127.0.0.1:8787".to_string();
            let mut allow_remote = false;
            let mut auth_token = env::var("SUBPIXEL_MCP_TOKEN")
                .ok()
                .filter(|t| !t.is_empty());
            let mut record_path: Option<PathBuf> = None;

            while let Some(arg) = iter.next() {
                match arg.as_str() {
                    "--transport" => {
                        transport = iter
                            .next()
                            .ok_or_else(|| "Missing value for --transport".to_string())?;
                    }
                    "--listen" => {
                        listen_addr = iter
                            .next()
                            .ok_or_else(|| "Missing value for --listen".to_string())?;
                    }
                    "--allow-remote" => allow_remote = true,
                    "--token" => {
                        auth_token = Some(
                            iter.next()
                                .ok_or_else(|| "Missing value for --token".to_string())?,
                        );
                    }
                    "--record-transitions" => {
                        let v = iter
                            .next()
                            .ok_or_else(|| "Missing value for --record-transitions".to_string())?;
                        record_path = Some(PathBuf::from(v));
                    }
                    "--version" | "-V" => return Ok(CommandMode::Version),
                    "--help" | "-h" => return Ok(CommandMode::Help),
                    other => return Err(format!("Unknown argument: {other}")),
                }
            }
            Ok(CommandMode::Serve {
                transport,
                listen_addr,
                allow_remote,
                auth_token,
                record_path,
            })
        }
    }
}

fn print_help() {
    println!(
        "subpixel-mcp {} — Zero-screenshot, byte-first Computer Use MCP server\n\n\
USAGE:\n  \
  subpixel-mcp [serve] [OPTIONS]\n  \
  subpixel-mcp doctor [--json]\n  \
  subpixel-mcp setup [--client all|agy|codex|opencode|claude-desktop|cursor] [--bin PATH]\n  \
  subpixel-mcp observe [--scope focused|all] [--max-nodes N]\n\n\
SERVE OPTIONS:\n  \
  --transport <stdio|streamable-http>   Transport mode (default: stdio)\n  \
  --listen <host:port>                  HTTP listen address (default: 127.0.0.1:8787)\n  \
  --allow-remote                        Permit non-loopback --listen (requires Bearer token)\n  \
  --token <TOKEN>                       Bearer token (or env SUBPIXEL_MCP_TOKEN)\n  \
  --record-transitions <PATH.jsonl>     Append JEPA TransitionRecord JSONL log\n  \
  -V, --version                         Print version\n  \
  -h, --help                            Print this help",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let mode = match parse_cli_args(env::args().skip(1)) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error: {e}\nRun `subpixel-mcp --help` for usage.");
            std::process::exit(2);
        }
    };

    match mode {
        CommandMode::Version => {
            println!("subpixel-mcp {}", env!("CARGO_PKG_VERSION"));
        }
        CommandMode::Help => {
            print_help();
        }
        CommandMode::Doctor { json_output } => {
            std::process::exit(run_doctor(json_output));
        }
        CommandMode::Setup { client, bin_path } => {
            run_setup(&client, bin_path.as_deref());
        }
        CommandMode::Observe { scope, max_nodes } => {
            let kill_switch = Arc::new(AtomicBool::new(false));
            let mut engine = match SubpixelEngine::init(kill_switch, None) {
                Ok(e) => e,
                Err(err) => {
                    eprintln!("subpixel-mcp failed to initialize backend: {err}");
                    std::process::exit(1);
                }
            };
            match engine.tool_screen_observe(&json!({
                "scope": scope,
                "include_byte_boxes": true,
                "max_nodes": max_nodes,
            })) {
                Ok(val) => println!(
                    "{}",
                    serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string())
                ),
                Err(e) => {
                    eprintln!("observe failed: {e}");
                    std::process::exit(1);
                }
            }
        }
        CommandMode::Serve {
            transport,
            listen_addr,
            allow_remote,
            auth_token,
            record_path,
        } => {
            let kill_switch = Arc::new(AtomicBool::new(false));
            install_sigusr1_kill_switch(Arc::clone(&kill_switch));

            let mut engine = match SubpixelEngine::init(kill_switch, record_path) {
                Ok(e) => e,
                Err(err) => {
                    eprintln!("subpixel-mcp failed to initialize backend: {err}");
                    std::process::exit(1);
                }
            };

            match transport.as_str() {
                "stdio" => run_stdio(&mut engine),
                "streamable-http" => run_http_server(
                    &mut engine,
                    &listen_addr,
                    allow_remote,
                    auth_token.as_deref(),
                ),
                other => {
                    eprintln!("Unsupported transport: {other}");
                    std::process::exit(2);
                }
            }
        }
    }
}

fn run_doctor(json_output: bool) -> i32 {
    let t0 = Instant::now();
    let wayland_display = env::var("WAYLAND_DISPLAY").ok();
    let xdg_runtime = env::var("XDG_RUNTIME_DIR").ok();
    let swaysock = env::var("SWAYSOCK").ok();
    let hypr_sig = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok();
    let kill_switch = Arc::new(AtomicBool::new(false));

    match SubpixelEngine::init(kill_switch, None) {
        Ok(mut engine) => {
            let init_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let caps = engine
                .tool_screen_capabilities()
                .unwrap_or_else(|_| json!({}));
            let obs = engine.tool_screen_observe(&json!({ "scope": "focused", "max_nodes": 12 }));
            let (obs_ok, obs_nodes, obs_bytes) = match &obs {
                Ok(v) => (
                    true,
                    v.get("ussg")
                        .and_then(|u| u.get("nodes"))
                        .and_then(|n| n.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0),
                    v.to_string().len(),
                ),
                Err(_) => (false, 0, 0),
            };

            if json_output {
                let report = json!({
                    "ok": obs_ok,
                    "version": env!("CARGO_PKG_VERSION"),
                    "init_ms": init_ms,
                    "env": {
                        "WAYLAND_DISPLAY": wayland_display,
                        "XDG_RUNTIME_DIR": xdg_runtime,
                        "SWAYSOCK_set": swaysock.is_some(),
                        "HYPRLAND_INSTANCE_SIGNATURE_set": hypr_sig.is_some(),
                    },
                    "capabilities": caps,
                    "sample_observe": {
                        "ok": obs_ok,
                        "nodes": obs_nodes,
                        "payload_bytes": obs_bytes,
                    }
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                let manifest = &caps["manifest"];
                println!("subpixel-mcp doctor (v{})", env!("CARGO_PKG_VERSION"));
                println!("  Status            : READY");
                println!(
                    "  Capability Level  : {}",
                    manifest["level"].as_str().unwrap_or("unknown")
                );
                println!(
                    "  Frame Backend     : {}",
                    manifest["frame_backend"].as_str().unwrap_or("unknown")
                );
                println!(
                    "  Window Backend    : {}",
                    manifest["window_tree_backend"]
                        .as_str()
                        .unwrap_or("none (MinimalByteOnly)")
                );
                println!(
                    "  Semantic Backend  : {}",
                    manifest["semantic_tree_backend"]
                        .as_str()
                        .unwrap_or("none (degraded)")
                );
                println!(
                    "  Input Backend     : {}",
                    manifest["input_backend"].as_str().unwrap_or("unknown")
                );
                println!(
                    "  Logical Bounds    : {}x{}",
                    caps["logical_bounds"]["width"], caps["logical_bounds"]["height"]
                );
                println!("  Probe + Warmup    : {init_ms:.2} ms");
                println!(
                    "  Live Sample USSG  : {} ({} nodes, {} bytes JSON)",
                    if obs_ok { "OK" } else { "FAILED" },
                    obs_nodes,
                    obs_bytes
                );
                println!("\nNext: run `subpixel-mcp setup` to copy config for your agent harness.");
            }
            if obs_ok { 0 } else { 1 }
        }
        Err(err) => {
            if json_output {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": false,
                        "error": err,
                        "env": {
                            "WAYLAND_DISPLAY": wayland_display,
                            "XDG_RUNTIME_DIR": xdg_runtime,
                            "SWAYSOCK_set": swaysock.is_some(),
                            "HYPRLAND_INSTANCE_SIGNATURE_set": hypr_sig.is_some(),
                        }
                    }))
                    .unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                eprintln!("subpixel-mcp doctor (v{})", env!("CARGO_PKG_VERSION"));
                eprintln!("  Status            : FAILED");
                eprintln!("  Error             : {err}");
                eprintln!("\nTroubleshooting hints:");
                eprintln!(
                    "  - Ensure you run inside an active wlroots Wayland session (Sway, SwayFX, Hyprland, Labwc, River)."
                );
                eprintln!(
                    "  - Verify WAYLAND_DISPLAY and XDG_RUNTIME_DIR are exported in the harness environment."
                );
                eprintln!("  - GNOME/KDE PipeWire+libei & X11 adapters are tracked for Gate 4.");
            }
            1
        }
    }
}

fn resolve_bin_path(override_bin: Option<&str>) -> String {
    if let Some(b) = override_bin {
        return b.to_string();
    }
    env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "subpixel-mcp".to_string())
}

fn run_setup(client: &str, bin_override: Option<&str>) {
    let bin = resolve_bin_path(bin_override);
    let show_all = client == "all";

    if show_all || client == "agy" {
        println!("# === Antigravity CLI (agy) ===");
        println!("agy mcp add subpixel {bin}");
        println!("# Or remote Streamable HTTP:");
        println!(
            "agy mcp add --header \"Authorization: Bearer $SUBPIXEL_MCP_TOKEN\" subpixel http://127.0.0.1:8787/mcp\n"
        );
    }
    if show_all || client == "codex" {
        println!("# === OpenAI Codex CLI ===");
        println!("codex mcp add subpixel -- {bin}");
        println!("# Or Streamable HTTP in ~/.codex/config.toml:");
        println!("# [mcp_servers.subpixel]");
        println!("# url = \"http://127.0.0.1:8787/mcp\"\n");
    }
    if show_all || client == "opencode" {
        println!("# === OpenCode (~/.config/opencode/opencode.json) ===");
        println!(
            "{}\n",
            serde_json::to_string_pretty(&json!({
                "mcp": {
                    "subpixel": {
                        "type": "local",
                        "command": [&bin],
                        "enabled": true
                    }
                }
            }))
            .unwrap_or_default()
        );
    }
    if show_all || client == "claude-desktop" || client == "cursor" {
        println!("# === Claude Desktop / Cursor / VS Code (mcpServers JSON) ===");
        println!(
            "{}\n",
            serde_json::to_string_pretty(&json!({
                "mcpServers": {
                    "subpixel": {
                        "command": &bin,
                        "args": ["--record-transitions", "/tmp/subpixel-transitions.jsonl"]
                    }
                }
            }))
            .unwrap_or_default()
        );
    }
}

fn run_stdio(engine: &mut SubpixelEngine) {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let _ = writeln!(out, "{err_resp}");
                let _ = out.flush();
                continue;
            }
        };

        if let Some(arr) = val.as_array() {
            let mut responses = Vec::new();
            for item in arr {
                if let Some(resp) = handle_jsonrpc_request(engine, item) {
                    responses.push(resp);
                }
            }
            if !responses.is_empty() {
                let _ = writeln!(out, "{}", Value::Array(responses));
                let _ = out.flush();
            }
        } else if let Some(resp) = handle_jsonrpc_request(engine, &val) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

fn is_loopback_addr(addr: &str) -> bool {
    addr.starts_with("127.0.0.1:") || addr.starts_with("localhost:") || addr.starts_with("[::1]:")
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn make_session_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("subpixel-{}-{ts}", std::process::id())
}

fn write_http_response(
    s: &mut TcpStream,
    status_line: &str,
    session_id: &str,
    content_type: Option<&str>,
    body: &str,
) {
    let mut hdrs = format!(
        "HTTP/1.1 {status_line}\r\n\
         Connection: close\r\n\
         Mcp-Session-Id: {session_id}\r\n\
         Access-Control-Allow-Origin: http://127.0.0.1\r\n\
         Access-Control-Allow-Methods: GET, POST, DELETE, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type, Authorization, Mcp-Session-Id\r\n\
         Content-Length: {}\r\n",
        body.len()
    );
    if let Some(ct) = content_type {
        hdrs.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    hdrs.push_str("\r\n");
    let _ = s.write_all(hdrs.as_bytes());
    if !body.is_empty() {
        let _ = s.write_all(body.as_bytes());
    }
}

fn run_http_server(
    engine: &mut SubpixelEngine,
    listen_addr: &str,
    allow_remote: bool,
    auth_token: Option<&str>,
) {
    if !is_loopback_addr(listen_addr) && (!allow_remote || auth_token.is_none()) {
        eprintln!(
            "Refusing non-loopback bind `{listen_addr}` without both `--allow-remote` and `--token <TOKEN>` (or SUBPIXEL_MCP_TOKEN)."
        );
        std::process::exit(2);
    }

    let listener = TcpListener::bind(listen_addr).expect("Failed to bind Streamable HTTP listener");
    let session_id = make_session_id();
    eprintln!(
        "subpixel-mcp Streamable HTTP listening on http://{listen_addr}/mcp (auth={})",
        if auth_token.is_some() {
            "bearer"
        } else {
            "loopback-open"
        }
    );

    for stream in listener.incoming().flatten() {
        let mut s = stream;
        let mut reader = BufReader::new(&s);
        let mut req_line = String::new();
        if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
            continue;
        }
        let mut parts = req_line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("/").to_string();

        let mut content_len: usize = 0;
        let mut authorization: Option<String> = None;
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if line == "\r\n" || line == "\n" {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':') {
                        let key = k.trim();
                        let val = v.trim();
                        if key.eq_ignore_ascii_case("content-length") {
                            content_len = val.parse::<usize>().unwrap_or(0);
                        } else if key.eq_ignore_ascii_case("authorization") {
                            authorization = Some(val.to_string());
                        }
                    }
                }
            }
        }

        if method == "OPTIONS" {
            write_http_response(&mut s, "204 No Content", &session_id, None, "");
            continue;
        }

        if method == "GET" && (path == "/healthz" || path == "/health") {
            let body = json!({
                "ok": true,
                "server": "subpixel-mcp",
                "version": env!("CARGO_PKG_VERSION"),
            })
            .to_string();
            write_http_response(
                &mut s,
                "200 OK",
                &session_id,
                Some("application/json"),
                &body,
            );
            continue;
        }

        if let Some(expected_tok) = auth_token {
            let supplied = authorization
                .as_deref()
                .and_then(|h| {
                    h.strip_prefix("Bearer ")
                        .or_else(|| h.strip_prefix("bearer "))
                })
                .unwrap_or("");
            if !constant_time_eq(supplied.as_bytes(), expected_tok.as_bytes()) {
                write_http_response(
                    &mut s,
                    "401 Unauthorized",
                    &session_id,
                    Some("application/json"),
                    "{\"error\":\"Unauthorized: missing or invalid Bearer token\"}",
                );
                continue;
            }
        }

        if method == "DELETE" {
            write_http_response(
                &mut s,
                "200 OK",
                &session_id,
                Some("application/json"),
                "{\"closed\":true}",
            );
            continue;
        }

        if method != "POST" {
            write_http_response(
                &mut s,
                "405 Method Not Allowed",
                &session_id,
                Some("application/json"),
                "{\"error\":\"Use POST /mcp for JSON-RPC requests\"}",
            );
            continue;
        }

        if content_len == 0 || content_len > 2 * 1024 * 1024 {
            write_http_response(
                &mut s,
                "400 Bad Request",
                &session_id,
                Some("application/json"),
                "{\"error\":\"Missing or invalid Content-Length\"}",
            );
            continue;
        }

        let mut body_buf = vec![0u8; content_len];
        if reader.read_exact(&mut body_buf).is_err() {
            continue;
        }
        let body = String::from_utf8_lossy(&body_buf);
        let req: Value = match serde_json::from_str(body.trim()) {
            Ok(v) => v,
            Err(e) => {
                let msg = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                })
                .to_string();
                write_http_response(
                    &mut s,
                    "400 Bad Request",
                    &session_id,
                    Some("application/json"),
                    &msg,
                );
                continue;
            }
        };

        if let Some(arr) = req.as_array() {
            let mut responses = Vec::new();
            for item in arr {
                if let Some(r) = handle_jsonrpc_request(engine, item) {
                    responses.push(r);
                }
            }
            if responses.is_empty() {
                write_http_response(&mut s, "202 Accepted", &session_id, None, "");
            } else {
                write_http_response(
                    &mut s,
                    "200 OK",
                    &session_id,
                    Some("application/json"),
                    &Value::Array(responses).to_string(),
                );
            }
        } else {
            match handle_jsonrpc_request(engine, &req) {
                Some(resp) => write_http_response(
                    &mut s,
                    "200 OK",
                    &session_id,
                    Some("application/json"),
                    &resp.to_string(),
                ),
                None => write_http_response(&mut s, "202 Accepted", &session_id, None, ""),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subcommands_and_legacy_flags() {
        assert_eq!(
            parse_cli_args(Vec::<String>::new()).unwrap(),
            CommandMode::Serve {
                transport: "stdio".into(),
                listen_addr: "127.0.0.1:8787".into(),
                allow_remote: false,
                auth_token: None,
                record_path: None,
            }
        );
        assert_eq!(
            parse_cli_args(["doctor".into(), "--json".into()]).unwrap(),
            CommandMode::Doctor { json_output: true }
        );
        assert_eq!(
            parse_cli_args(["setup".into(), "--client".into(), "agy".into()]).unwrap(),
            CommandMode::Setup {
                client: "agy".into(),
                bin_path: None,
            }
        );
        assert_eq!(
            parse_cli_args([
                "--transport".into(),
                "streamable-http".into(),
                "--listen".into(),
                "0.0.0.0:9090".into(),
                "--allow-remote".into(),
                "--token".into(),
                "secret".into(),
            ])
            .unwrap(),
            CommandMode::Serve {
                transport: "streamable-http".into(),
                listen_addr: "0.0.0.0:9090".into(),
                allow_remote: true,
                auth_token: Some("secret".into()),
                record_path: None,
            }
        );
    }

    #[test]
    fn constant_time_and_loopback_guards_behave_strictly() {
        assert!(constant_time_eq(b"tok_123", b"tok_123"));
        assert!(!constant_time_eq(b"tok_123", b"tok_124"));
        assert!(!constant_time_eq(b"short", b"longer"));
        assert!(is_loopback_addr("127.0.0.1:8787"));
        assert!(is_loopback_addr("[::1]:8787"));
        assert!(!is_loopback_addr("0.0.0.0:8787"));
    }
}
