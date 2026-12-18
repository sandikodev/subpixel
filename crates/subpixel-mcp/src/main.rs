mod engine;
mod mcp;

use engine::SubpixelEngine;
use mcp::handle_jsonrpc_request;
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

static KILL_FLAG: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sigusr1(_sig: libc::c_int) {
    KILL_FLAG.store(true, Ordering::Relaxed);
}

fn install_sigusr1_kill_switch(mirror: Arc<AtomicBool>) {
    // SAFETY: Async-signal-safe handler sets a static AtomicBool.
    unsafe {
        libc::signal(libc::SIGUSR1, handle_sigusr1 as *const () as libc::sighandler_t);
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

fn main() {
    let mut args = std::env::args().skip(1);
    let mut transport = "stdio".to_string();
    let mut listen_addr = "127.0.0.1:8787".to_string();
    let mut record_path: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--transport" => {
                if let Some(v) = args.next() {
                    transport = v;
                }
            }
            "--listen" => {
                if let Some(v) = args.next() {
                    listen_addr = v;
                }
            }
            "--record-transitions" => {
                if let Some(v) = args.next() {
                    record_path = Some(PathBuf::from(v));
                }
            }
            "--help" | "-h" => {
                println!(
                    "subpixel-mcp [--transport stdio|streamable-http] [--listen 127.0.0.1:8787] [--record-transitions path.jsonl]"
                );
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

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
        "streamable-http" => run_loopback_http(&mut engine, &listen_addr),
        other => {
            eprintln!("Unsupported transport: {other}");
            std::process::exit(2);
        }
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
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let _ = writeln!(out, "{err_resp}");
                let _ = out.flush();
                continue;
            }
        };
        if let Some(resp) = handle_jsonrpc_request(engine, &req) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

fn run_loopback_http(engine: &mut SubpixelEngine, listen_addr: &str) {
    if !listen_addr.starts_with("127.0.0.1:") && !listen_addr.starts_with("[::1]:") {
        eprintln!("Refusing non-loopback bind {listen_addr}; use 127.0.0.1:<port> behind TLS/auth proxy.");
        std::process::exit(2);
    }

    let listener = TcpListener::bind(listen_addr).expect("Failed to bind loopback HTTP listener");
    eprintln!("subpixel-mcp Streamable HTTP listening on http://{listen_addr}/mcp");

    for stream in listener.incoming().flatten() {
        let mut s = stream;
        let mut reader = BufReader::new(&s);
        let mut content_len: usize = 0;
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if line == "\r\n" || line == "\n" {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':')
                        && k.trim().eq_ignore_ascii_case("content-length")
                    {
                        content_len = v.trim().parse::<usize>().unwrap_or(0);
                    }
                }
            }
        }

        if content_len == 0 || content_len > 2 * 1024 * 1024 {
            let msg = "{\"error\":\"Missing or invalid Content-Length\"}";
            let resp = format!(
                "HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                msg.len(),
                msg
            );
            let _ = s.write_all(resp.as_bytes());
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
                let msg = format!("{{\"error\":\"{e}\"}}");
                let resp = format!(
                    "HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    msg.len(),
                    msg
                );
                let _ = s.write_all(resp.as_bytes());
                continue;
            }
        };
        let resp_body = handle_jsonrpc_request(engine, &req)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "{}".to_string());
        let http_resp = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            resp_body.len(),
            resp_body
        );
        let _ = s.write_all(http_resp.as_bytes());
    }
}
