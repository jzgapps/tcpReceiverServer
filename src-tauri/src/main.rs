// En release no se abre ventana de consola (la app es de bandeja/ventana).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::{TcpListener, TcpStream, UdpSocket, SocketAddr};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use std::process::Command;
use std::os::windows::process::CommandExt;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use serde::{Deserialize, Serialize};

const DEFAULT_PORT: u16 = 57892;
/// Nombre único de la regla de firewall (una sola, por programa).
const RULE_NAME: &str = "tcpReceiverServer";
/// CREATE_NO_WINDOW: los procesos hijo (PowerShell) corren sin ventana de
/// consola visible; sin esto Windows abre una consola por cada ejecución.
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    ip: String,
    port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Config { ip: "0.0.0.0".into(), port: DEFAULT_PORT }
    }
}

struct AppState {
    config: Arc<Mutex<Config>>,
    running: Arc<AtomicBool>,
    listener_handle: Mutex<Option<thread::JoinHandle<()>>>,
    bound: Arc<Mutex<Option<String>>>,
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

fn exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// true si ya existe exactamente una regla `tcpReceiverServer` apuntando a
/// nuestro exe y no queda ninguna regla vieja por puerto.
fn firewall_rule_ok() -> bool {
    let exe = exe_path();
    let script = format!(
        "$r = Get-NetFirewallRule -DisplayName '{RULE_NAME}' -ErrorAction SilentlyContinue; \
         $old = Get-NetFirewallRule -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -like '{RULE_NAME}_*' }}; \
         if (-not $r -or $old) {{ exit 1 }}; \
         $p = @($r | Get-NetFirewallApplicationFilter).Program; \
         if ($p -notcontains '{exe}') {{ exit 1 }}; exit 0"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Crea (o repara) la única regla de firewall: entrada permitida, cualquier
/// protocolo y todos los puertos, limitada a la ruta de nuestro ejecutable.
/// Sin privilegios pide elevación (UAC) una sola vez.
fn ensure_firewall_rule() {
    if firewall_rule_ok() {
        return;
    }
    let exe = exe_path();
    let script = format!(
        "Get-NetFirewallRule -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -like '{RULE_NAME}*' }} | Remove-NetFirewallRule; \
         New-NetFirewallRule -Name '{RULE_NAME}' -DisplayName '{RULE_NAME}' -Direction Inbound -Action Allow -Enabled True -Profile Any -Program '{exe}' -Protocol Any | Out-Null"
    );
    let direct = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if direct {
        return;
    }
    let tmp = std::env::temp_dir().join("tcpReceiverServer_firewall.ps1");
    if std::fs::write(&tmp, &script).is_err() {
        return;
    }
    let _ = Command::new("powershell").args([
        "-NoProfile",
        "-Command",
        &format!(
            "Start-Process powershell -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"{}\"'",
            tmp.display()
        ),
    ]).creation_flags(CREATE_NO_WINDOW).status();
}

// ---------------- WebSocket (soporte opcional, sin dependencias) ----------------

/// SHA-1 (RFC 3174) — suficiente para el accept key del handshake WebSocket.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for i in 0..5 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for g in data.chunks(3) {
        let b = [g[0], *g.get(1).unwrap_or(&0), *g.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if g.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if g.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Sec-WebSocket-Accept (RFC 6455 §4.2.2).
fn ws_accept_key(key: &str) -> String {
    let guid = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    base64_encode(&sha1(format!("{key}{guid}").as_bytes()))
}

fn header_value(head: &str, name: &str) -> Option<String> {
    head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        if k.trim().eq_ignore_ascii_case(name) {
            Some(v.trim().to_string())
        } else {
            None
        }
    })
}

/// Atiende una conexión WebSocket: responde 101, decodifica frames y pega
/// cada mensaje de texto/binario recibido.
fn ws_session(stream: &mut TcpStream, key: &str, mut rd: Vec<u8>, app: AppHandle) {
    // Una sesión WebSocket puede estar mucho tiempo sin mensajes: sin timeout.
    let _ = stream.set_read_timeout(None);
    let resp = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        ws_accept_key(key)
    );
    if stream.write_all(resp.as_bytes()).is_err() {
        return;
    }
    let _ = stream.flush();

    let mut chunk = [0u8; 4096];
    let mut msg: Vec<u8> = Vec::new();

    loop {
        // Procesa todos los frames completos ya acumulados.
        loop {
            if rd.len() < 2 {
                break;
            }
            let fin = rd[0] & 0x80 != 0;
            let opcode = rd[0] & 0x0F;
            let masked = rd[1] & 0x80 != 0;
            let mut len = (rd[1] & 0x7F) as usize;
            let mut off = 2;
            if len == 126 {
                if rd.len() < 4 {
                    break;
                }
                len = u16::from_be_bytes([rd[2], rd[3]]) as usize;
                off = 4;
            } else if len == 127 {
                if rd.len() < 10 {
                    break;
                }
                len = u64::from_be_bytes(rd[2..10].try_into().unwrap()) as usize;
                off = 10;
            }
            let mask_off = if masked { 4 } else { 0 };
            if rd.len() < off + mask_off + len {
                break;
            }
            let mut payload = rd[off + mask_off..off + mask_off + len].to_vec();
            if masked {
                let m = &rd[off..off + 4];
                for (i, b) in payload.iter_mut().enumerate() {
                    *b ^= m[i % 4];
                }
            }
            rd.drain(..off + mask_off + len);

            match opcode {
                // Texto, binario o continuación: acumula y pega al FIN.
                0x0 | 0x1 | 0x2 => {
                    msg.extend_from_slice(&payload);
                    if fin {
                        let text = String::from_utf8_lossy(&msg).into_owned();
                        msg.clear();
                        if !text.is_empty() {
                            set_clipboard_and_paste(&text, false);
                            let _ = app.emit("tcp:received", serde_json::json!({ "text": text }));
                        }
                    }
                }
                // Close: responde y termina.
                0x8 => {
                    let _ = stream.write_all(&[0x88, 0x00]);
                    let _ = stream.flush();
                    return;
                }
                // Ping: responde Pong con el mismo payload.
                0x9 => {
                    let mut pong = vec![0x8A, payload.len() as u8];
                    pong.extend_from_slice(&payload);
                    let _ = stream.write_all(&pong);
                    let _ = stream.flush();
                }
                _ => {} // Pong y reservados: se ignoran.
            }
        }

        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(n) => rd.extend_from_slice(&chunk[..n]),
            Err(_) => return,
        }
    }
}

/// Separa el texto de su terminador de línea. Devuelve (texto sin `\n`/`\r`
/// finales, true si el emisor mandó terminador). El terminador delimita el
/// mensaje; si existía, después de pegar se simula Enter.
fn split_eol(bytes: &[u8]) -> (String, bool) {
    let raw = String::from_utf8_lossy(bytes);
    let text = raw.trim_end_matches(&['\n', '\r'][..]).to_string();
    let had_eol = raw.len() != text.len();
    (text, had_eol)
}

/// Decodifica bytes UTF-8 (aunque un carácter multibyte venga partido entre
/// dos lecturas), los pega en el cursor activo y los emite a la UI.
fn paste_bytes(app: &AppHandle, bytes: &[u8]) {
    let (text, press_enter) = split_eol(bytes);
    if !text.is_empty() {
        set_clipboard_and_paste(&text, press_enter);
        let _ = app.emit("tcp:received", serde_json::json!({ "text": text }));
    }
}

fn set_clipboard_and_paste(text: &str, press_enter: bool) {
    let escaped = text.replace("'", "''");
    let _ = Command::new("powershell")
        .args(&[
            "-NoProfile", "-Command",
            &format!("Set-Clipboard -Value '{}'", escaped),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let script = if press_enter {
        "$sh = New-Object -ComObject WScript.Shell; $sh.SendKeys('^v'); Start-Sleep -Milliseconds 120; $sh.SendKeys('{ENTER}')"
    } else {
        "$sh = New-Object -ComObject WScript.Shell; $sh.SendKeys('^v')"
    };
    let _ = Command::new("powershell")
        .args(&["-NoProfile", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

fn tcp_listener(app: AppHandle, config: Arc<Mutex<Config>>, running: Arc<AtomicBool>, bound: Arc<Mutex<Option<String>>>) {
    let cfg = (*config.lock().unwrap()).clone();
    let addr: SocketAddr = format!("{}:{}", cfg.ip, cfg.port)
        .parse()
        .unwrap_or_else(|_| format!("0.0.0.0:{}", cfg.port).parse().unwrap());

    match TcpListener::bind(&addr) {
        Ok(listener) => {
            let _ = listener.set_nonblocking(true);
            *bound.lock().unwrap() = Some(format!("{}:{}", cfg.ip, cfg.port));
            let _ = app.emit("tcp:listening", serde_json::json!({ "port": cfg.port, "ip": cfg.ip }));

            while running.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // En Windows el socket aceptado hereda el nonblocking del
                        // listener: sin esto, el primer read falla con WouldBlock
                        // antes de llegaran los datos de la red y se descarta todo.
                        let _ = stream.set_nonblocking(false);
                        // Las cabeceras llegan en el primeros ms; si no llega nada
                        // en 15 s se trata como TCP plano (o se descarta).
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
                        let app_clone = app.clone();
                        thread::spawn(move || {
                            let mut chunk = [0u8; 4096];
                            let mut acc: Vec<u8> = Vec::new();

                            // Lee la cabecera inicial para decidir: ¿WebSocket o TCP plano?
                            let ws_key = loop {
                                if !acc.is_empty() && !acc.starts_with(b"GET ") {
                                    break None; // no es HTTP: es TCP plano
                                }
                                if let Some(pos) = acc.windows(4).position(|w| w == b"\r\n\r\n") {
                                    let head = String::from_utf8_lossy(&acc[..pos]).into_owned();
                                    break header_value(&head, "sec-websocket-key");
                                }
                                if acc.len() > 16 * 1024 {
                                    break None;
                                }
                                match stream.read(&mut chunk) {
                                    Ok(0) => break None,
                                    Ok(n) => acc.extend_from_slice(&chunk[..n]),
                                    Err(_) => break None,
                                }
                            };

                            if let Some(key) = ws_key {
                                // Descarta las cabeceras; el resto ya son frames.
                                if let Some(pos) = acc.windows(4).position(|w| w == b"\r\n\r\n") {
                                    acc.drain(..pos + 4);
                                }
                                ws_session(&mut stream, &key, acc, app_clone);
                                return;
                            }

                            // TCP plano: acumula BYTES (para no romper UTF-8 multibyte
                            // partido entre lecturas) y pega cada mensaje al llegar un
                            // '\n', tras 300 ms de silencio (clientes que no envían '\n')
                            // o al cerrar la conexión. Sigue leyendo: la conexión se mantiene.
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
                            let mut pending: Vec<u8> = acc;
                            let mut silence: u32 = 0;
                            loop {
                                if let Some(pos) = pending.iter().position(|&b| b == b'\n') {
                                    let msg: Vec<u8> = pending.drain(..=pos).collect();
                                    paste_bytes(&app_clone, &msg);
                                    silence = 0;
                                    continue;
                                }
                                if silence > 0 && !pending.is_empty() {
                                    let msg = std::mem::take(&mut pending);
                                    paste_bytes(&app_clone, &msg);
                                    silence = 0;
                                    continue;
                                }
                                match stream.read(&mut chunk) {
                                    Ok(0) => {
                                        if !pending.is_empty() {
                                            paste_bytes(&app_clone, &pending);
                                        }
                                        return;
                                    }
                                    Ok(n) => {
                                        pending.extend_from_slice(&chunk[..n]);
                                        silence = 0;
                                    }
                                    Err(e)
                                        if e.kind() == std::io::ErrorKind::TimedOut
                                            || e.kind() == std::io::ErrorKind::WouldBlock =>
                                    {
                                        silence += 1;
                                        if silence > 200 {
                                            return; // ~60 s sin datos: se cierra
                                        }
                                    }
                                    Err(_) => {
                                        if !pending.is_empty() {
                                            paste_bytes(&app_clone, &pending);
                                        }
                                        return;
                                    }
                                }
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
            *bound.lock().unwrap() = None;
            let _ = app.emit("tcp:error", serde_json::json!({ "message": e.to_string() }));
        }
    }
}

fn do_restart(app: AppHandle, state: &tauri::State<'_, AppState>) {
    state.running.store(false, Ordering::Relaxed);
    if let Some(handle) = state.listener_handle.lock().unwrap().take() {
        let _ = handle.join();
    }
    *state.bound.lock().unwrap() = None;
    state.running.store(true, Ordering::Relaxed);
    let config_inner = state.config.clone();
    let running_inner = state.running.clone();
    let bound_inner = state.bound.clone();
    let handle = thread::spawn(move || tcp_listener(app, config_inner, running_inner, bound_inner));
    *state.listener_handle.lock().unwrap() = Some(handle);
}

#[tauri::command]
fn get_config(state: tauri::State<'_, AppState>) -> Config {
    (*state.config.lock().unwrap()).clone()
}

#[tauri::command]
fn set_config(ip: String, port: u16, state: tauri::State<'_, AppState>) {
    let new_cfg = Config { ip, port: if port == 0 { DEFAULT_PORT } else { port } };
    *state.config.lock().unwrap() = new_cfg.clone();
    save_config(&new_cfg);
}

#[tauri::command]
fn get_local_ip() -> String {
    local_ip()
}

#[tauri::command]
fn restart_server(app: AppHandle, state: tauri::State<'_, AppState>) {
    do_restart(app, &state);
}

#[tauri::command]
fn get_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

#[tauri::command]
fn get_status(state: tauri::State<'_, AppState>) -> Option<String> {
    state.bound.lock().unwrap().clone()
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
            bound: Arc::new(Mutex::new(None)),
        })
        .setup(|app| {
            ensure_firewall_rule();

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
            let bound_inner = state.bound.clone();
            let app_for_thread = app_handle.clone();
            let handle = thread::spawn(move || tcp_listener(app_for_thread, config_inner, running_inner, bound_inner));
            *state.listener_handle.lock().unwrap() = Some(handle);

            // ---- Menú de aplicación (Archivo) ----
            let restart_item = MenuItem::with_id(&app_handle, "restart", "Reiniciar servidor", true, None::<&str>)?;
            let tray_item = MenuItem::with_id(&app_handle, "tray", "Minimizar a bandeja", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(&app_handle, "quit", "Salir", true, None::<&str>)?;

            let archivo_menu = tauri::menu::SubmenuBuilder::new(&app_handle, "Archivo")
                .item(&restart_item)
                .item(&tray_item)
                .separator()
                .item(&quit_item)
                .build()?;
            let main_menu = MenuBuilder::new(&app_handle).item(&archivo_menu).build()?;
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
            let show_item = MenuItem::with_id(&app_handle, "show", "Mostrar ventana", true, None::<&str>)?;
            let tray_quit_item = MenuItem::with_id(&app_handle, "tray_quit", "Salir", true, None::<&str>)?;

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
            // prevent_close() es obligatorio en Tauri 2: sin él la ventana se
            // destruye igual aunque se oculte, y al ser la última la app sale.
            let window = app.get_webview_window("main").unwrap();
            let window_clone = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window_clone.hide();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_config, set_config, get_local_ip, restart_server, get_version, get_status])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vector de ejemplo del RFC 6455 §1.3: valida SHA-1 + Base64 del handshake.
    #[test]
    fn ws_accept_key_rfc6455() {
        assert_eq!(
            ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn header_value_case_insensitive() {
        let head = "GET / HTTP/1.1\r\nUpgrade: websocket\r\nSec-WebSocket-Key: ABC123==\r\n";
        assert_eq!(header_value(head, "sec-websocket-key"), Some("ABC123==".into()));
        assert_eq!(header_value(head, "missing"), None);
    }
}
