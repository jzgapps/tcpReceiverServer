# tcpReceiverServer — Reglas del proyecto

- Stack: Rust + Tauri 2 (Vite + React + TypeScript).
- Server TCP: escucha en puerto configurable (default 57892), pega lo recibido en la app/contenedor con cursor activo mediante portapapeles.
- Bandera de sistema: al cerrar la ventana, la app se queda escuchando en la bandeja.
- Firewall: se agrega regla entrante al puerto de escucha al iniciar.
- No usar librerías externas para cosas que la stdlib ya hace.
- **Cada vez que se recompile, se debe instalar el MSI generado** en `src-tauri/target/release/bundle/msi/`. El MSI debe ser capaz de actualizar todos los archivos dentro de la carpeta de instalación (no solo el .exe), para que una nueva versión sobreescriba correctamente la previa.
