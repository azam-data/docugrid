fn main() {
    // Every IPC command must be listed here *and* granted in
    // `capabilities/main.json`; anything else is rejected by Tauri's ACL.
    let manifest = tauri_build::AppManifest::new().commands(&["app_info", "ipc"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run tauri-build");
}
