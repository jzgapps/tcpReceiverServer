# tcpReceiverServer

Servidor TCP ligero de escritorio para recibir datos por WiFi y pegarlos automáticamente en la aplicación que tenga la ventana activa (o donde esté el cursor).

Construido con **Rust + Tauri 2**.

## ¿Qué hace?

1. Lee la dirección IP local del equipo.
2. Escucha en un puerto TCP configurable (por defecto **57892**).
3. Agrega una regla al firewall de Windows para aceptar conexiones entrantes por ese puerto.
4. Cuando se recibe información, la escribe en el portapapeles y simula **Ctrl+V** en la ventana con el foco, pegando el texto en cualquier aplicación activa.
5. Al cerrar la ventana, la aplicación se queda en la **bandeja del sistema** y sigue escuchando el puerto.

## Configuración

Desde la ventana de la aplicación puedes:

- Ver la IP local detectada.
- Cambiar el puerto de escucha y guardarlo (se persiste en `config.json` junto al ejecutable).
- Ver el último texto recibido.

## Requisitos

- Windows 10 o 11.
- El ejecutable generado (`.msi` / `.exe`) de la sección **Releases**.

## Construir desde el código

Requiere [Rust](https://rustup.rs/) y [Node.js](https://nodejs.org/).

```bash
# Instalar dependencias de Node
npm install

# Compilar con Tauri (genera el instalador en src-tauri/target/release/bundle)
npm run build
# o
cargo tauri build
```

## Licencia

[MIT](LICENSE)
