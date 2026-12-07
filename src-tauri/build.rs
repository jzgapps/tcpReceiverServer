fn main() {
    // Embebe en el .exe: icono (recurso 32512), información de versión/fabricante
    // y el manifiesto de Windows (Common Controls v6 -> corrige TaskDialogIndirect).
    if let Err(e) = tauri_build::try_build(
        tauri_build::Attributes::new().windows_attributes(
            tauri_build::WindowsAttributes::new()
                .app_manifest(include_str!("tcp_receiver_server.exe.manifest")),
        ),
    ) {
        panic!("{e}");
    }
}
