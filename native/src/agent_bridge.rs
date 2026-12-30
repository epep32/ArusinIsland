use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::updater::APP_VERSION;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum AgentCommand {
    DropFile {
        path: String,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        open_transfer: bool,
    },
    SendNote {
        text: String,
        #[serde(default)]
        title: Option<String>,
    },
    SetActivity {
        title: String,
        #[serde(default)]
        detail: Option<String>,
        #[serde(default)]
        progress: Option<u8>,
    },
    ClearActivity {
        #[serde(default)]
        message: Option<String>,
    },
    Toast {
        title: String,
        body: String,
    },
}

fn queue_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("agent-queue")
}

static QUEUE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn enqueue_command(data_dir: &Path, cmd: &AgentCommand) -> Result<(), String> {
    let dir = queue_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed creating agent queue: {e}"))?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = QUEUE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stem = format!("{ts:016}-{seq:08}-{}", Uuid::new_v4().simple());
    let tmp = dir.join(format!("{stem}.next"));
    let final_path = dir.join(format!("{stem}.json"));
    let payload = serde_json::to_vec(cmd).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, payload).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &final_path).map_err(|e| e.to_string())?;
    crate::island_win::notify_agent_ipc();
    Ok(())
}

pub fn drain_queue(data_dir: &Path) -> Vec<AgentCommand> {
    let dir = queue_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();

    let mut out = Vec::with_capacity(paths.len());
    for p in paths {
        if let Ok(raw) = std::fs::read(&p) {
            if let Ok(cmd) = serde_json::from_slice::<AgentCommand>(&raw) {
                out.push(cmd);
            }
        }
        let _ = std::fs::remove_file(&p);
    }
    out
}

pub const MCP_HTTP_PORT: u16 = 47822;
pub const MCP_HTTP_PATH: &str = "/mcp";

pub fn mcp_http_url(port: u16) -> String {
    let port = if port == 0 { MCP_HTTP_PORT } else { port };
    format!("http://127.0.0.1:{port}{MCP_HTTP_PATH}")
}

/// Config siap tempel untuk client MCP yang mendukung Streamable HTTP.
/// Alamatnya URL lengkap (localhost + port + path), bukan IP mentah.
pub fn mcp_http_config_snippet(port: u16) -> String {
    serde_json::to_string_pretty(&json!({
        "mcpServers": {
            "arusin-island": {
                "url": mcp_http_url(port)
            }
        }
    }))
    .unwrap_or_default()
}

/// Config stdio lama, tetap disediakan untuk client yang hanya bisa stdio.
pub fn mcp_stdio_config_snippet() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| r"C:\Users\<USER>\AppData\Local\Programs\Arusin Island\Arusin-Island-Native.exe".into());
    serde_json::to_string_pretty(&json!({
        "mcpServers": {
            "arusin-island": {
                "command": exe,
                "args": ["--mcp"]
            }
        }
    }))
    .unwrap_or_default()
}

pub fn mcp_config_snippet() -> String {
    mcp_http_config_snippet(MCP_HTTP_PORT)
}

pub fn handle_mcp_request(data_dir: &Path, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(|m| m.as_str())?;
    let id = req.get("id").cloned();

    if id.is_none() {
        return None;
    }
    let id = id.unwrap();

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": req.get("params").and_then(|p| p.get("protocolVersion")).and_then(|v| v.as_str()).unwrap_or("2025-03-26"),
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "arusin-island",
                    "version": APP_VERSION
                }
            }
        })),
        "resources/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"resources": []}})),
        "resources/templates/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"resourceTemplates": []}})),
        "prompts/list" => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"prompts": []}})),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": [
                    {
                        "name": "arusin_drop_file",
                        "description": "Drop a local file (e.g. finished build, APK, ZIP, report) directly into Arusin Island's Phone Transfer shelf so the user can download it to their phone immediately.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "path": {
                                    "type": "string",
                                    "description": "Absolute local path to the file to share."
                                },
                                "message": {
                                    "type": "string",
                                    "description": "Optional short status message shown in Dynamic Island toast."
                                },
                                "open_transfer": {
                                    "type": "boolean",
                                    "description": "If true, expands the Dynamic Island Transfer tab right away."
                                }
                            },
                            "required": ["path"]
                        }
                    },
                    {
                        "name": "arusin_send_note",
                        "description": "Send a short text note, URL, or snippet to Arusin Island's Phone Transfer notes.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "text": {
                                    "type": "string",
                                    "description": "Text content or link to send to the phone transfer list."
                                },
                                "title": {
                                    "type": "string",
                                    "description": "Optional sender/title shown in toast."
                                }
                            },
                            "required": ["text"]
                        }
                    },
                    {
                        "name": "arusin_set_activity",
                        "description": "Display a live AI Agent task and optional percentage progress (0-100) on Arusin Island.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "title": {
                                    "type": "string",
                                    "description": "Short task title (e.g. 'Building APK', 'Running Tests')."
                                },
                                "detail": {
                                    "type": "string",
                                    "description": "Optional sub-status detail."
                                },
                                "progress": {
                                    "type": "integer",
                                    "minimum": 0,
                                    "maximum": 100,
                                    "description": "Optional completion percentage 0..100."
                                }
                            },
                            "required": ["title"]
                        }
                    },
                    {
                        "name": "arusin_clear_activity",
                        "description": "Clear the active AI Agent progress pill on Arusin Island and optionally show a completion toast.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "message": {
                                    "type": "string",
                                    "description": "Optional completion notification shown on Dynamic Island."
                                }
                            }
                        }
                    }
                ]
            }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

            let res: Result<String, String> = (|| match name {
                "arusin_drop_file" => {
                    let path_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let p = Path::new(path_str);
                    if path_str.is_empty() || !p.is_file() {
                        Err(format!("File not found: {path_str}"))
                    } else {
                        let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                        let message = args.get("message").and_then(|v| v.as_str()).map(String::from);
                        let open_transfer = args.get("open_transfer").and_then(|v| v.as_bool()).unwrap_or(false);
                        let file_name = abs.file_name().and_then(|n| n.to_str()).unwrap_or(path_str).to_string();
                        enqueue_command(
                            data_dir,
                            &AgentCommand::DropFile {
                                path: abs.to_string_lossy().into_owned(),
                                message,
                                open_transfer,
                            },
                        )?;
                        Ok(format!("Dropped '{file_name}' into Arusin Island Transfer shelf."))
                    }
                }
                "arusin_send_note" => {
                    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if text.is_empty() {
                        Err("text must not be empty".into())
                    } else {
                        let title = args.get("title").and_then(|v| v.as_str()).map(String::from);
                        enqueue_command(data_dir, &AgentCommand::SendNote { text, title })?;
                        Ok("Sent note to Arusin Island Transfer.".into())
                    }
                }
                "arusin_set_activity" => {
                    let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if title.is_empty() {
                        Err("title must not be empty".into())
                    } else {
                        let detail = args.get("detail").and_then(|v| v.as_str()).map(String::from);
                        let progress = args
                            .get("progress")
                            .and_then(|v| v.as_u64())
                            .map(|n| n.min(100) as u8);
                        enqueue_command(
                            data_dir,
                            &AgentCommand::SetActivity {
                                title: title.clone(),
                                detail,
                                progress,
                            },
                        )?;
                        Ok(format!("Updated Dynamic Island live activity: {title}"))
                    }
                }
                "arusin_clear_activity" => {
                    let message = args.get("message").and_then(|v| v.as_str()).map(String::from);
                    enqueue_command(data_dir, &AgentCommand::ClearActivity { message })?;
                    Ok("Cleared Dynamic Island live activity.".into())
                }
                _ => Err(format!("Unknown tool: {name}")),
            })();

            match res {
                Ok(msg) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": msg }]
                    }
                })),
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "isError": true,
                        "content": [{ "type": "text", "text": err }]
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}


/// Server MCP Streamable HTTP di 127.0.0.1 saja (bukan LAN, bukan IP mentah).
/// Endpoint: POST http://127.0.0.1:<port>/mcp  (JSON-RPC)
///           GET  http://127.0.0.1:<port>/mcp  (info/status, buat cek di browser)
/// Port 47822 dicoba dulu; kalau dipakai, port bebas lain dan port aslinya
/// dikembalikan supaya setting menampilkan URL yang benar-benar jalan.
pub fn spawn_mcp_http_server(data_dir: PathBuf, preferred_port: u16) -> Option<u16> {
    let listener = TcpListener::bind(("127.0.0.1", preferred_port))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .ok()?;
    let port = listener.local_addr().ok()?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if let Ok(stream) = stream {
                let dir = data_dir.clone();
                std::thread::spawn(move || handle_mcp_http_conn(stream, &dir, port));
            }
        }
    });
    Some(port)
}

fn http_respond(stream: &mut TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nMcp-Session-Id: arusin-island\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn handle_mcp_http_conn(mut stream: TcpStream, data_dir: &Path, port: u16) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let path = path.split('?').next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let line = line.trim();
                if line.is_empty() {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    if k.eq_ignore_ascii_case("content-length") {
                        content_length = v.trim().parse().unwrap_or(0);
                    }
                }
            }
            Err(_) => return,
        }
    }
    if path != MCP_HTTP_PATH && path != "/" {
        http_respond(&mut stream, "404 Not Found", &json!({"error": "not found", "mcp": mcp_http_url(port)}).to_string());
        return;
    }
    if method == "GET" {
        http_respond(&mut stream, "200 OK", &json!({
            "name": "arusin-island",
            "version": APP_VERSION,
            "transport": "streamable-http",
            "url": mcp_http_url(port),
            "usage": "POST JSON-RPC ke URL ini, atau tempel config MCP dari setting Arusin Island > AI Agent."
        }).to_string());
        return;
    }
    if method != "POST" {
        http_respond(&mut stream, "405 Method Not Allowed", &json!({"error": "use POST"}).to_string());
        return;
    }
    if content_length == 0 || content_length > 1024 * 1024 {
        http_respond(&mut stream, "400 Bad Request", &json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"empty or too large body"}}).to_string());
        return;
    }
    let mut body = vec![0u8; content_length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let Ok(req) = serde_json::from_slice::<Value>(&body) else {
        http_respond(&mut stream, "400 Bad Request", &json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}}).to_string());
        return;
    };
    // Batch JSON-RPC + notifikasi (tanpa id -> 202, sesuai Streamable HTTP).
    if let Some(arr) = req.as_array() {
        let resps: Vec<Value> = arr.iter().filter_map(|r| handle_mcp_request(data_dir, r)).collect();
        if resps.is_empty() {
            http_respond(&mut stream, "202 Accepted", "");
        } else {
            http_respond(&mut stream, "200 OK", &Value::Array(resps).to_string());
        }
        return;
    }
    match handle_mcp_request(data_dir, &req) {
        Some(resp) => http_respond(&mut stream, "200 OK", &resp.to_string()),
        None => http_respond(&mut stream, "202 Accepted", ""),
    }
}

pub fn run_mcp_server(data_dir: PathBuf) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(req) = serde_json::from_str::<Value>(trimmed) {
            if let Some(resp) = handle_mcp_request(&data_dir, &req) {
                if let Ok(text) = serde_json::to_string(&resp) {
                    writeln!(stdout, "{text}")?;
                    stdout.flush()?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_protocol_and_queue_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("arusin-mcp-test-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&tmp).unwrap();
        let sample = tmp.join("demo-build.zip");
        std::fs::write(&sample, b"hello arusin").unwrap();

        let init = handle_mcp_request(&tmp, &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"})).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "arusin-island");

        let tools = handle_mcp_request(&tmp, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 4);

        let drop_resp = handle_mcp_request(
            &tmp,
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "arusin_drop_file",
                    "arguments": {
                        "path": sample.to_string_lossy(),
                        "message": "Build selesai!",
                        "open_transfer": true
                    }
                }
            }),
        )
        .unwrap();
        assert!(drop_resp["result"]["isError"].is_null());

        let act_resp = handle_mcp_request(
            &tmp,
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "arusin_set_activity",
                    "arguments": { "title": "Building Release", "progress": 75 }
                }
            }),
        )
        .unwrap();
        assert!(act_resp["result"]["isError"].is_null());

        let cmds = drain_queue(&tmp);
        assert_eq!(cmds.len(), 2);
        assert!(matches!(&cmds[0], AgentCommand::DropFile { open_transfer: true, .. }));
        assert!(matches!(&cmds[1], AgentCommand::SetActivity { progress: Some(75), .. }));
        assert!(drain_queue(&tmp).is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mcp_http_endpoint_answers() {
        let tmp = std::env::temp_dir().join(format!("arusin-mcp-http-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&tmp).unwrap();
        let port = spawn_mcp_http_server(tmp.clone(), 0).expect("bind mcp http");
        assert!(port > 0);
        assert_eq!(mcp_http_url(port), format!("http://127.0.0.1:{port}/mcp"));
        assert!(mcp_http_config_snippet(port).contains(&mcp_http_url(port)));

        let post = |body: &str| -> String {
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(c, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            out
        };
        let init = post(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#);
        assert!(init.contains("200 OK") && init.contains("arusin-island"), "{init}");
        let tools = post(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        assert!(tools.contains("arusin_drop_file"), "{tools}");
        let call = post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"arusin_send_note","arguments":{"text":"halo mcp"}}}"#);
        assert!(call.contains("Sent note"), "{call}");
        assert_eq!(drain_queue(&tmp).len(), 1);
        let notif = post(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert!(notif.contains("202"), "{notif}");

        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        assert!(out.contains("streamable-http"), "{out}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
