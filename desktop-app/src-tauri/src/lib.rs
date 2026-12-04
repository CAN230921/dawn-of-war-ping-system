use dow4_desktop_backend::{session::RoomState, tauri_api};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const MAIN_LABEL: &str = "main";
const OVERLAY_LABEL: &str = "ping-overlay";

#[tauri::command]
async fn open_overlay_window(app: AppHandle) -> Result<(), String> {
    let main = app
        .get_webview_window(MAIN_LABEL)
        .ok_or("找不到主窗口")?;
    let monitor = main
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("找不到主窗口所在的显示器")?;

    let window = match app.get_webview_window(OVERLAY_LABEL) {
        Some(window) => window,
        None => WebviewWindowBuilder::new(
            &app,
            OVERLAY_LABEL,
            WebviewUrl::App("index.html?mode=overlay".into()),
        )
        .title("DOW4 Tactical Overlay")
        .transparent(true)
        .decorations(false)
        .visible(false)
        .focused(false)
        .focusable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .build()
        .map_err(|e| e.to_string())?,
    };

    let result = show_passive_overlay(&window, &monitor);
    if result.is_err() {
        let _ = window.hide();
        let _ = window.destroy();
    }
    result
}

fn show_passive_overlay(window: &WebviewWindow, monitor: &tauri::Monitor) -> Result<(), String> {
    window
        .set_position(*monitor.position())
        .map_err(|e| e.to_string())?;
    window.set_size(*monitor.size()).map_err(|e| e.to_string())?;
    window
        .set_ignore_cursor_events(true)
        .map_err(|e| format!("无法开启鼠标穿透：{e}"))?;

    #[cfg(windows)]
    verify_windows_click_through(window)?;

    if window.get_webview_window(MAIN_LABEL).is_none() {
        return Err("主窗口已关闭".into());
    }
    window.show().map_err(|e| e.to_string())?;

    #[cfg(windows)]
    verify_windows_click_through(window)?;

    Ok(())
}

#[cfg(windows)]
fn verify_windows_click_through(window: &WebviewWindow) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
    };

    // Reading the HWND through Tauri waits for earlier window commands to run.
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let required = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
    let style = unsafe { GetWindowLongW(hwnd.0, GWL_EXSTYLE) } as u32;
    if style & required != required {
        return Err("Windows 未启用悬浮窗点穿，已取消显示".into());
    }
    Ok(())
}

#[tauri::command]
fn close_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(OVERLAY_LABEL) {
        window.destroy().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(RoomState::default())
        .on_window_event(|window, event| {
            if window.label() == MAIN_LABEL && matches!(event, WindowEvent::Destroyed) {
                let _ = close_overlay_window(window.app_handle().clone());
            }
        })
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
