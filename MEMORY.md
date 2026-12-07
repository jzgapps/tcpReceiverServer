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

## GitHub
- Repo: https://github.com/jzgapps/tcpReceiverServer (última release pública: v0.1.2)
- Licencia: MIT (LICENSE en repo)
- **REGLA: no subir releases nuevas hasta que el usuario confirme que funciona**

## Pendientes
- Confirmación del usuario de v0.1.3 → entonces subir release a GitHub
- Versión web del sender (configurar IP/puerto y enviar info)
