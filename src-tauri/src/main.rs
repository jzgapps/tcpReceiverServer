use std::net::{TcpListener, UdpSocket, SocketAddr};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use std::process::Command;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use serde::{Deserialize, Serialize};

const DEFAULT_PORT: u16 = 57892;

#[derive(Clone, Serialize, Deserialize, Default)]
struct Config {
    ip: String,
    port: u16,
}

struct AppState {
    config: Arc<Mutex<Config>>,
    running: Arc<AtomicBool>,
    listener_handle: Mutex<Option<thread::JoinHandle<()>>>,
}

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

fn tcp_listener(app: AppHandle, config: Arc<Mutex<Config>>, running: Arc<AtomicBool>) {
    let cfg = (*config.lock().unwrap()).clone();
    let addr: SocketAddr = format!("{}:{}", cfg.ip, cfg.port)
        .parse()
        .unwrap_or_else(|_| format!("0.0.0.0:{}", cfg.port).parse().unwrap());

    match TcpListener::bind(&addr) {
        Ok(listener) => {
            let _ = listener.set_nonblocking(true);
            let _ = app.emit("tcp:listening", serde_json::json!({ "port": cfg.port, "ip": cfg.ip }));

            while running.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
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
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(_) => break,
                }
            }
        }
        Err(e) => {
            let _ = app.emit("tcp:error", serde_json::json!({ "message": e.to_string() }));
        }
    }
}

fn do_restart(app: AppHandle, state: &tauri::State<'_, AppState>) {
    state.running.store(false, Ordering::Relaxed);
    if let Some(handle) = state.listener_handle.lock().unwrap().take() {
        let _ = handle.join();
    }
    state.running.store(true, Ordering::Relaxed);
    let config_inner = state.config.clone();
    let running_inner = state.running.clone();
    let handle = thread::spawn(move || tcp_listener(app, config_inner, running_inner));
    *state.listener_handle.lock().unwrap() = Some(handle);
}

#[tauri::command]
fn get_config(state: tauri::State<'_, AppState>) -> Config {
    (*state.config.lock().unwrap()).clone()
}

#[tauri::command]
fn set_config(new_cfg: Config, state: tauri::State<'_, AppState>) {
    *state.config.lock().unwrap() = new_cfg.clone();
    save_config(&new_cfg);
}

#[tauri::command]
fn get_local_ip() -> String {
    local_ip()
}

#[tauri::command]
fn restart_server_cmd(app: AppHandle, state: tauri::State<'_, AppState>) {
    do_restart(app, &state);
}

fn tray_icon() -> Image<'static> {
    Image::from_app_icon_resource(32).unwrap_or_else(|_| {
        Image::new_owned(vec![0, 0, 0, 0], 1, 1)
    })
}

fn main() {
    tauri::Builder::default()
        .manage(AppState {
            config: Arc::new(Mutex::new(load_config())),
            running: Arc::new(AtomicBool::new(true)),
            listener_handle: Mutex::new(None),
        })
        .setup(|app| {
            let cfg = load_config();
            add_firewall_rule(cfg.port);

            // ---- Crear ventana principal programáticamente ----
            let app_handle = app.handle().clone();
            let window = WebviewWindowBuilder::new(&app_handle, "main", WebviewUrl::default())
                .title("tcpReceiverServer")
                .inner_size(560.0, 480.0)
                .resizable(true)
                .build()?;
            let _ = window.show();
            let _ = window.set_focus();

            let state = app.state::<AppState>();
            let config_inner = state.config.clone();
            let running_inner = state.running.clone();
            let app_for_thread = app_handle.clone();
            let handle = thread::spawn(move || tcp_listener(app_for_thread, config_inner, running_inner));
            *state.listener_handle.lock().unwrap() = Some(handle);

            // ---- Menú de aplicación (Archivo) ----
            let restart_item = MenuItem::new(&app_handle, "restart", true, None::<&str>)?;
            let tray_item = MenuItem::new(&app_handle, "tray", true, None::<&str>)?;
            let quit_item = MenuItem::new(&app_handle, "quit", true, None::<&str>)?;

            let main_menu = MenuBuilder::new(&app_handle)
                .item(&restart_item)
                .item(&tray_item)
                .separator()
                .item(&quit_item)
                .build()?;
            app_handle.set_menu(main_menu)?;

            // ---- Eventos del menú de aplicación ----
            let app_evt = app_handle.clone();
            app_handle.on_menu_event(move |app, event| match event.id.as_ref() {
                "restart" => {
                    let state = app.state::<AppState>();
                    do_restart(app.clone(), &state);
                }
                "tray" => {
                    let _ = app_evt.get_webview_window("main").unwrap().hide();
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            });

            // ---- Bandeja del sistema ----
            let show_item = MenuItem::new(&app_handle, "show", true, None::<&str>)?;
            let tray_quit_item = MenuItem::new(&app_handle, "tray_quit", true, None::<&str>)?;

            let tray_menu = MenuBuilder::new(&app_handle)
                .item(&show_item)
                .separator()
                .item(&tray_quit_item)
                .build()?;

            let tray_icon = tray_icon();

            TrayIconBuilder::new()
                .icon(tray_icon)
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        let window = app.get_webview_window("main").unwrap();
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                    "tray_quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(move |_tray, event| {
                    if let TrayIconEvent::DoubleClick { .. } = event {
                        let app = _tray.app_handle();
                        let window = app.get_webview_window("main").unwrap();
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                })
                .build(app)?;

            // ---- Cierre de la ventana: ocultar a bandeja, no salir ----
            let window = app.get_webview_window("main").unwrap();
            let window_clone = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { .. } = event {
                    let _ = window_clone.hide();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_config, set_config, get_local_ip, restart_server_cmd])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
