# Memoria del proyecto

## Qué es
App de escritorio (Tauri 2 + Rust) que sirve como servidor TCP para recibir datos por WiFi y pegarlos en la aplicación con ventana activa (o cursor).

## Estado (2026-12-07: v0.1.3 — INSTALADA Y EN PRUEBA, NO subida a GitHub)
- Servidor TCP: escucha IP local + puerto configurable (default 57892), reiniciable
- Firewall: regla entrante vía netsh al iniciar y al guardar config
- Portapapeles + Ctrl+V vía PowerShell al recibir datos (probado: funciona)
- Bandeja de sistema: al cerrar ventana se oculta y sigue escuchando (icono vía `Image::from_app_icon_resource(32)`)
- Menú "Archivo": Reiniciar servidor, Minimizar a bandeja, Salir (con `with_id`)
- Bandeja: Mostrar ventana, Salir + doble clic abre la interfaz
- Config persistente en config.json (junto al .exe; escritura en Program Files verificada OK)
- Frontend React + Vite + index.css: tema oscuro, IP/Puerto editables, botón único "Conectar" (guarda + reconecta), indicador LED de estado, último texto recibido, versión visible (v0.1.3)
- .msi generado: tcpReceiverServer_0.1.3_x64_en-US.msi (instalado y verificado)
- Fabricante "Jeyson Zuñiga" + versión en propiedades del .exe (via tauri_build + bundle.publisher/copyright)

## Correcciones v0.1.3 (raíz de cada bug)
1. **Icono no aparecía (exe/acceso directo/bandeja)**: `icons/app.ico` era en realidad un PNG de 253 bytes. Regenerado con `cargo tauri icon icon.svg` → `icons/icon.ico` (ICO válido). `tauri.conf.json` ahora apunta a `icons/icon.ico`.
2. **build.rs no llamaba a `tauri_build::build()`**: solo usaba embed-resource para el manifiesto. Ahora llama `tauri_build::try_build()` con nuestro manifiesto → embebe icono (recurso 32512), información de versión/fabricante y manifiesto de Windows. Se eliminó `embed-resource` (ya no se usa `tcp_receiver_server.rc`).
3. **Conectar no hacía nada**: el frontend invocaba `restart_server` pero el comando Rust se llamaba `restart_server_cmd`. Renombrado a `restart_server`.
4. **Guardar no guardaba**: `invoke('set_config', next)` pasaba `{ip, port}` pero el parámetro Rust era `new_cfg: Config`. Reescrito como `set_config(ip: String, port: u16, ...)`.
5. **Menús no funcionaban**: `MenuItem::new(&app, "restart", ...)` usa el texto como etiqueta y genera id automático (muda `next_id`), nunca coincidía con `event.id`. Ahora `MenuItem::with_id(...)` con ids explícitos + submenú "Archivo".
6. **Puerto 0 en primer arranque**: `Config::default()` daba `port=0` (derive Default). Ahora `impl Default` con `0.0.0.0:57892`.
7. **Botón Guardar eliminado**: "Conectar" ahora guarda la config + agrega regla de firewall + reinicia el servidor.
8. **Versión visible en UI**: comando propio `get_version` (los `getVersion()`/plugin core fallaban por permisos de capabilities).
9. **Estado inicial "Detenido" en UI**: el evento `tcp:listening` se emitía antes de que React se suscribiera. Ahora hay comando `get_status` (devuelve `bound`) que consulta el estado real al montar + estado se limpia al reiniciar/fallar el bind.
10. **Consola negra al abrir el exe**: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` en main.rs.

## Verificación v0.1.3 (local)
- exe: CompanyName "Jeyson Zuñiga", FileVersion 0.1.3, icono 40x40 extraído OK; instalado = build (SHA256 coincide)
- Acceso directo del Menú Inicio: ProductIcon del MSI = ICO válido (11487 bytes)
- Icono de bandeja: presente en el área de iconos ocultos (círculo azul + caja blanca, coincide con icon.svg)
- UI: muestra v0.1.3, LED verde "Escuchando en <ip>:<puerto>"
- Botón Conectar/Reconectar: funcionó (config.json pasó de 57892 a 57891 y el listener rebindeó) — probado por el usuario
- TCP: acepta conexiones en la IP/puerto configurados

## v0.1.3 ronda 2 (2026-12-07, después de prueba del usuario: "no puede enviar datos")
**Firewall (pedido explícito del usuario):**
- Eliminadas 10 reglas viejas generadas por `add_firewall_rule(puerto)` (4× `tcpReceiverServer_0`, 4× `_57892`, 1× `_57891` y duplicados): se creaba una regla por puerto en cada arranque/guardado → siempre duplicadas.
- Creada UNA sola regla `tcpReceiverServer`: Programa = `C:\Program Files\tcpReceiverServer\tcp_receiver_server.exe`, Protocolo = Any, Puertos = Any (todos), Perfiles = Any, Entrada/Permitir/Habilitada.
- En código: `add_firewall_rule` eliminada → `ensure_firewall_rule()` (verifica que exista la regla con nuestra ruta y sin viejas `tcpReceiverServer_*`; si falta, la crea con elevación UAC una vez vía .ps1 en Temp). Ya no se crean reglas al guardar config.

**Causa raíz de "no llegaban los datos":**
- La app escuchaba SOLO en `192.168.1.12:57891` → conexiones a `127.0.0.1`/`localhost:57891` las capturaba **"Barcode to PC server"** (app de terceros instalada que usa el puerto 57891 en `::` IPv6). Verificado: la conexión la aceptaba el PID de Barcode.
- Ahora `config.json` tiene `ip: 0.0.0.0` → bind en `0.0.0.0:57891`. Pruebas secuenciales: TCP plano desde LAN (192.168.1.12) ✓ y desde localhost (127.0.0.1) ✓ llegan a la app.
- Ojo: Barcode to PC sigue escuchando en `::` (IPv6) el57891 — si un cliente usa `localhost` resolviendo a `::1`, iría a Barcode.

**Hallazgo pendiente de confirmación:**
- Llegó un **handshake WebSocket** (`GET / HTTP/1.1 … Upgrade: websocket`, Sec-WebSocket-Key) desde 192.168.1.6 y se pegó como texto → si el cliente del usuario habla WebSocket, conecta pero la app no responde `101 Switching Protocols` y no decodifica frames. Preguntado al usuario: ¿TCP plano o WebSocket?

## v0.1.3 ronda 3 (2026-12-07): doble protocolo + bug nonblocking
- Usuario respondió "no lo sé / probar los dos" → **soporte automático TCP plano + WebSocket** en `main.rs`, sin dependencias nuevas:
  - `sha1()` (RFC 3174), `base64_encode()`, `ws_accept_key()` (GUID RFC 6455), `header_value()`.
  - Detección al aceptar: si arranca con `GET ` y trae `Sec-WebSocket-Key` → `ws_session()`: responde `101 Switching Protocols`, decodifica frames (máscara, longitudes 7/16/64 bits, fragmentos FIN, ping→pong, close), y **pega cada mensaje de texto/binario al llegar**.
  - Si no → TCP plano como antes (lee hasta `\n` o cierre).
  - Tests: `ws_accept_key_rfc6455` (vector RFC 6455 §1.3) y `header_value_case_insensitive` — pasan.
- **Bug raíz de "desde la LAN no llegaba nada"**: en Windows el socket **aceptado hereda el `nonblocking`** del listener → el primer `read()` devolvía `WouldBlock` antes de llegaran los datos de la red → se abortaba el hilo sin pegar (se veía `CloseWait` sin datos). En localhost los datos llegaban al instante, por eso ahí funcionaba (intermitente). Fix: `stream.set_nonblocking(false)` al aceptar.
- **Pruebas finales (puerto actual 57892, config 0.0.0.0):** TCP plano LAN ✓ · TCP plano localhost ✓ · WebSocket `ws://192.168.1.12:57892/` handshake `Open` + mensaje pegado ✓.
- El usuario cambió el puerto a 57892 (config.json) — probablemente con el botón Conectar, otra confirmación de que funciona.
- Firewall verificado tras reinicios: 1 sola regla `tcpReceiverServer` (protocolo Any, puertos Any, programa = exe), 0 reglas viejas.

## v0.1.3 ronda 4 (2026-12-07): mensajes UTF-8 sin `\n`
- Usuario: "la conexión ya se mantiene, pero un mensaje UTF-8 no llega; ¿influye que el cliente tenga IP 192.168.1.12 y el server 0.0.0.0?" → **No influye** (0.0.0.0 = todas las interfaces).
- Diagnóstico reproducido: TCP plano con UTF-8 **con `\n` llegaba ✓**, **sin `\n` no llegaba nunca** — el handler esperaba salto de línea o cierre, y el cliente ahora mantiene la conexión abierta (los datos se quedaban en el búfer). WebSocket+UTF-8 llegaba ✓ → el cliente del usuario es TCP plano sin `\n`.
- Fix en el handler TCP plano:
  - Acumula **bytes** (no String por chunk) → UTF-8 multibyte partido entre lecturas ya no se rompe; decodifica al pegar (`paste_bytes()`).
  - Fin de mensaje por: `\n` · **300 ms de silencio** (`set_read_timeout`) · cierre de conexión · error.
  - Sigue leyendo tras pegar → **varios mensajes en la misma conexión** ✓.
  - Timeouts: 15 s en la fase de detección de cabeceras; sin timeout en sesión WS; ~60 s sin datos cierra la conexión TCP.
- Pruebas (puerto 57892): T1 UTF-8 sin newline ✓ · T2 con newline ✓ · T3 2º mensaje en misma conexión ✓ · WS UTF-8 ✓ · WS mensaje 249 chars (longitud extendida 126) ✓

## v0.1.3 ronda 5 (2026-12-07): sin ventanas de PowerShell al pegar
- Usuario: "al leer se abre una ventana de PowerShell cada vez, ¿se puede evitar?" → Sí: cada lectura lanzaba 2 `powershell.exe` (Set-Clipboard + SendKeys) y al ser app sin consola Windows les abría ventana.
- Fix: `CREATE_NO_WINDOW` (0x08000000) via `CommandExt::creation_flags()` en TODOS los `Command::new("powershell")`: `firewall_rule_ok`, comando directo de `ensure_firewall_rule`, comando de elevación UAC, y los dos de `set_clipboard_and_paste`.
- **Bug corregido de paso:** el comando de elevación UAC (`Start-Process -Verb RunAs`) no se ejecutaba nunca porque faltaba `.status()` (la expresión se creaba y se descartaba) → añadido `.status()` + `creation_flags`.
- Verificación: pegado OK y **cero ventanas de consola visibles** durante la prueba (monitoreo de MainWindowHandle de powershell/conhost/pwsh durante 8 s).

## v0.1.3 ronda 6 (2026-12-07): X → bandeja + historial de lecturas
- Usuario: "al pulsar Cerrar de la barra de títulos el programa se cierra (debe ir a bandeja)" y "no aparecen los mensajes en el historial de lecturas".
- **Bug X → cierre total:** el handler `CloseRequested` solo hacía `hide()` → en Tauri 2 eso NO basta: sin `api.prevent_close()` la ventana se destruye igual y al ser la última la app sale. Fix: `CloseRequested { api, .. } => { api.prevent_close(); window.hide(); }` (verificado en fuente tauri-2.13.0 `app.rs`/`tauri-runtime-wry` `on_close_requested`: si `rx.try_recv()` no da `true`, destruye la ventana).
- **Bug historial vacío:** `src-tauri/capabilities/` **no existía** → `gen/schemas/capabilities.json` = `{}` → cero permisos ACL → el JS no podía ejecutar `listen()` (`core:event:allow-listen` denegado) → NINGÚN evento (`tcp:received`, `tcp:listening`, `tcp:error`) llegaba a la UI (el estado "Escuchando" se veía porque venía de `get_status`, un invoke de la app que no requiere permisos). Fix: nuevo `src-tauri/capabilities/default.json` con `windows:["main"]` y `permissions:["core:default"]` (incluye `core:event:default`).
- **UI:** panel "Último texto recibido" → **"Historial de lecturas"**: lista `{hora, texto}`, más reciente arriba, tope 50, estilos `.historial` en index.css.
- Verificación final: mensaje UTF-8 sin `\n` → aparece en historial con hora ✓ · X (WM_SYSCOMMAND SC_CLOSE) → proceso vivo, ventana oculta, sigue escuchando 0.0.0.0:57892 ✓ · restaurar ✓ · 1 regla firewall ✓ · `cargo test` 2/2 ✓ · exe instalado = build ✓.
- Ojo: pruebas con `PostMessage(WM_CLOSE)`/`SC_CLOSE` a un HWND obtenido en otro momento dieron falsos negativos (WebView2 crea ventanas top-level auxiliares; `Process.MainWindowHandle` puede devolver otra). Fiable: enumerar por título "tcpReceiverServer" con EnumWindows en el momento del test.

## v0.1.3 PUBLICADA (2026-12-07)
- Usuario confirmó "está funcionando correctamente" → autorizado el push.
- Código subido a `origin/master`: `3891cc5..50c1494` (6 commits: e410a66, ffc4163, 9d32b5a, bf48be7, 4aa2d96, 50c1494).
- **Release `v0.1.3`** publicada (no draft) con asset `tcpReceiverServer_0.1.3_x64_en-US.msi` (3 158 016 bytes, build final sin diagnóstico): https://github.com/jzgapps/tcpReceiverServer/releases/tag/v0.1.3
- Notas de release en español (recepción, firewall, interfaz, sistema). `gh` autenticado como JZGSena.

## GitHub
- Repo: https://github.com/jzgapps/tcpReceiverServer (última release pública: v0.1.2)
- Licencia: MIT (LICENSE en repo)
- **REGLA: no subir releases nuevas hasta que el usuario confirme que funciona**

## Pendientes
- Confirmación del usuario de v0.1.3 → entonces subir release a GitHub
- Versión web del sender (configurar IP/puerto y enviar info)
