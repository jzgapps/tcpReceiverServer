# Memoria del proyecto

## Qué es
App de escritorio (Tauri + Rust) que sirve como servidor TCP para recibir datos por WiFi y pegarlos en la aplicación con ventana activa (o cursor).

## Estructura (planeada)
- src-tauri/src/main.rs — punto de entrada, servidor TCP, tray, firewall, portapapeles
- src-tauri/src/config.rs — configuración (ip, puerto)
- src/ — frontend Vite + React TS (menú de configuración)

## Historial
- 2026-12-07: proyecto creado, AGENTS.md y MEMORY.md iniciales.

## Pendientes
- Inicializar proyecto Tauri
- Implementar servidor TCP + tray + firewall + portapapeles
- Frontend de configuración
- Compilar .exe
- Subir a GitHub con release, README y licencia
