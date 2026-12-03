use dow4_desktop_backend::{session::RoomState, tauri_api};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const OVERLAY_LABEL: &str = "ping-overlay";

#[tauri::command]
fn open_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(OVERLAY_LABEL) {
        existing.show().map_err(|e| e.to_string())?;
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(
        &app,
        OVERLAY_LABEL,
        WebviewUrl::App("index.html?mode=overlay".into()),
    )
    .title("DOW4 Tactical Overlay")
    .transparent(true)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .fullscreen(true)
    .resizable(false)
    .shadow(false)
    .build()
    .map_err(|e| e.to_string())?;

    let _ = window.set_ignore_cursor_events(true);
    Ok(())
}

#[tauri::command]
fn close_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(OVERLAY_LABEL) {
        window.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn set_overlay_click_through(app: AppHandle, ignore: bool) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(OVERLAY_LABEL) {
        window
            .set_ignore_cursor_events(ignore)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(RoomState::default())
        .invoke_handler(tauri::generate_handler![
            tauri_api::make_room_invite,
            tauri_api::join_room,
            tauri_api::leave_room,
            tauri_api::send_room_ping,
            tauri_api::project_viewport_click,
            tauri_api::project_minimap_click,
            tauri_api::place_minimap_ping,
            open_overlay_window,
            close_overlay_window,
            set_overlay_click_through,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
