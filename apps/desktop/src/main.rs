#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

#[tauri::command]
fn ready(window: tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
fn api_base() -> String {
    std::env::var("MOONRISE_API").unwrap_or_else(|_| "http://127.0.0.1:8080".into())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ready, api_base])
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                let handle = w.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                    let _ = handle.show();
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri");
}
