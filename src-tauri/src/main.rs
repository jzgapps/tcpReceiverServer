use std::net::{TcpListener, UdpSocket, SocketAddr};
use std::io::Read;
use std::thread;
use std::sync::{Arc, Mutex};
use std::process::Command;
use tauri::{AppHandle, Emitter, Manager, State};
use serde::{Deserialize, Serialize};

const DEFAULT_PORT: u16 = 57892;

#[derive(Clone, Serialize, Deserialize, Default)]
struct Config {
    ip: String,
    port: u16,
}

struct AppConfig(Mutex<Config>);

fn config_path() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default()
        .join("config.json")
        .to_string_lossy()
        .into_owned()
}

fn load_config() -> Config {
    let path = config_path();
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(cfg: &Config) {
    let path = config_path();
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(&path, json);
    }
}

fn local_ip() -> String {
    match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => match s.connect("8.8.8.8:80").and_then(|_| s.local_addr()) {
            Ok(addr) => addr.ip().to_string(),
            Err(_) => "127.0.0.1".into(),
        },
        Err(_) => "127.0.0.1".into(),
    }
}

fn add_firewall_rule(port: u16) {
    let name = format!("tcpReceiverServer_{}", port);
    let _ = Command::new("netsh")
        .args(&[
            "advfirewall", "firewall", "add", "rule",
            &format!("name={}", name),
            "dir=in", "action=allow", "protocol=TCP",
            &format!("localport={}", port),
        ])
        .output();
}

fn remove_firewall_rule(port: u16) {
    let name = format!("tcpReceiverServer_{}", port);
    let _ = Command::new("netsh")
        .args(&[
            "advfirewall", "firewall", "delete", "rule",
            &format!("name={}", name),
        ])
        .output();
}

fn set_clipboard_and_paste(text: &str) {
    let escaped = text.replace("'", "''");
    let _ = Command::new("powershell")
        .args(&[
            "-NoProfile", "-Command",
            &format!("Set-Clipboard -Value '{}'", escaped),
        ])
        .output();
    let _ = Command::new("powershell")
        .args(&[
            "-NoProfile", "-Command",
            "$sh = New-Object -ComObject WScript.Shell; $sh.SendKeys('^v')",
        ])
        .output();
}

fn tcp_listener(app: AppHandle, config: Arc<Mutex<Config>>) {
    let cfg = config.lock().unwrap().clone();
    let addr: SocketAddr = format!("{}:{}", cfg.ip, cfg.port)
        .parse()
        .unwrap_or_else(|_| format!("0.0.0.0:{}", cfg.port).parse().unwrap());

    match TcpListener::bind(&addr) {
        Ok(listener) => {
            let _ = app.emit("tcp:listening", serde_json::json!({ "port": cfg.port, "ip": cfg.ip }));
            for stream in listener.incoming() {
                if let Ok(mut stream) = stream {
                    let app_clone = app.clone();
                    thread::spawn(move || {
                        let mut buf = [0u8; 4096];
                        let mut received = String::new();
                        loop {
                            match stream.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    received.push_str(&String::from_utf8_lossy(&buf[..n]));
                                    if received.contains('\n') { break; }
                                }
                                Err(_) => break,
                            }
                        }
                        let text = received.trim_end_matches(&['\n', '\r'][..]).to_string();
                        if !text.is_empty() {
                            set_clipboard_and_paste(&text);
                            let _ = app_clone.emit("tcp:received", serde_json::json!({ "text": text }));
                        }
                    });
                }
            }
        }
        Err(e) => {
            let _ = app.emit("tcp:error", serde_json::json!({ "message": e.to_string() }));
        }
    }
}

#[tauri::command]
fn get_config(state: State<'_, AppConfig>) -> Config {
    state.0.lock().unwrap().clone()
}

#[tauri::command]
fn set_config(new_cfg: Config, state: State<'_, AppConfig>) {
    {
        let mut cfg = state.0.lock().unwrap();
        *cfg = new_cfg.clone();
    }
    save_config(&new_cfg);
}

#[tauri::command]
fn get_local_ip() -> String {
    local_ip()
}

fn main() {
    tauri::Builder::default()
        .manage(AppConfig(Mutex::new(load_config())))
        .setup(|app| {
            let cfg = load_config();
            let config_arc = Arc::new(Mutex::new(cfg));
            add_firewall_rule(config_arc.lock().unwrap().port);

            let app_handle = app.handle().clone();
            let config_clone = config_arc.clone();
            thread::spawn(move || tcp_listener(app_handle, config_clone));

            let window = app.get_webview_window("main").unwrap();
            let window_clone = window.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    let _ = window_clone.hide();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_config, set_config, get_local_ip])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
