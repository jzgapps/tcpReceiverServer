# Memoria del proyecto

## Qué es
App de escritorio (Tauri 2 + Rust) que sirve como servidor TCP para recibir datos por WiFi y pegarlos en la aplicación con ventana activa (o cursor).

## Estado (2026-12-07: COMPLETO v0.1.1)
- Servidor TCP: escucha IP local + puerto configurable (default 57892), reiniciable
- Firewall: regla entrante vía netsh al iniciar
- Portapapeles + Ctrl+V vía PowerShell al recibir datos
- Bandeja de sistema: al cerrar ventana se oculta y sigue escuchando
- Menú Archivo: Reiniciar, Minimizar a bandeja, Salir
- Bandeja: Mostrar, Salir + doble clic abre la interfaz
- Config persistente en config.json
- Frontend React + Vite (IP, puerto, estado, último texto recibido, botón Guardar/Reiniciar)
- .msi generado: tcpReceiverServer_0.1.1_x64_en-US.msi
- icon.svg creado (recurso de referencia)
- tcp_receiver_server.exe.manifest embebido en el .exe (corrige TaskDialogIndirect en Windows)
- Ventana creada programáticamente (WebviewWindowBuilder) con show() + set_focus()
- Cada recompila se debe instalar el MSI para actualizar todos los archivos de instalación

## GitHub
- Repo: https://github.com/jzgapps/tcpReceiverServer
- Release v0.1.1: https://github.com/jzgapps/tcpReceiverServer/releases/tag/v0.1.1 (con .msi corregido + README)
- Licencia: MIT (LICENSE en repo)

## Pendientes (pendiente de indicación del usuario)
- Versión web del sender (configurar IP/puerto y enviar info)
