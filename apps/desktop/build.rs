//! Prepara risorse e permessi della finestra.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Solo i comandi elencati qui possono ricevere un permesso: gli altri restano irraggiungibili.
    let commands = tauri_build::AppManifest::new().commands(&[
        "call_operation",
        "watch_repository",
        "unwatch_repository",
        "ask_before_closing",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))?;
    Ok(())
}
