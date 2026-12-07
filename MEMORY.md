# Memoria del proyecto

## Qué es
App de escritorio (Tauri 2 + Rust) que sirve como servidor TCP para recibir datos por WiFi y pegarlos en la aplicación con ventana activa (o cursor).

## Estado (2026-12-07: COMPLETO)
- Servidor TCP: escucha IP local + puerto configurable (default 57892)
- Firewall: regla entrante vía netsh al iniciar
- Portapapeles + Ctrl+V vía PowerShell al recibir datos
- Bandeja de sistema: al cerrar ventana se oculta y sigue escuchando
- Config persistente en config.json
- Frontend React + Vite (IP, puerto, estado, último texto recibido)
- .msi generado: tcpReceiverServer_0.1.0_x64_en-US.msi

## GitHub
- Repo: https://github.com/jzgapps/tcpReceiverServer
- Release v0.1.0: https://github.com/jzgapps/tcpReceiverServer/releases/tag/v0.1.0 (con .msi + README)
- Licencia: MIT (LICENSE en repo)

## Pendientes (pendiente de indicación del usuario)
- Versión web del sender (configurar IP/puerto y enviar info)
