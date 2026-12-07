# tcpReceiverServer — Reglas del proyecto

- Stack: Rust + Tauri 2 (Vite + React + TypeScript).
- Server TCP: escucha en puerto configurable (default 57892), pega lo recibido en la app/contenedor con cursor activo mediante portapapeles.
- Bandera de sistema: al cerrar la ventana, la app se queda escuchando en la bandeja.
- Firewall: se agrega regla entrante al puerto de escucha al iniciar.
- No usar librerías externas para cosas que la stdlib ya hace.
