#[cfg(all(feature = "automation", not(debug_assertions)))]
compile_error!(
    "The `automation` feature exposes an unauthenticated JavaScript bridge and must not be \
     enabled in release builds."
);

#[cfg(all(desktop, debug_assertions, feature = "automation"))]
const AUTOMATION_BIND_ADDRESS: &str = "127.0.0.1";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(all(desktop, debug_assertions, feature = "automation"))]
    let builder = builder
        .plugin(
            tauri_plugin_mcp_bridge::Builder::new()
                .bind_address(AUTOMATION_BIND_ADDRESS)
                .build(),
        )
        .setup(|app| {
            use tauri::Manager;

            // Granted at runtime rather than from capabilities/ so that builds without the
            // bridge never reference its permissions.
            app.add_capability(include_str!("../automation-capability.json"))?;
            Ok(())
        });

    builder
        .plugin(tauri_plugin_device_ai_apis::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
