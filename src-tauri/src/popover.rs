use crate::{notifications, tray};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, WebviewWindow, WindowEvent};

const MARGIN: f64 = 8.0;
static HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("popover")
}

pub fn init(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    let handle = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => hide(&handle),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&handle);
        }
        _ => {}
    });
}

pub fn is_visible(app: &AppHandle) -> bool {
    window(app).is_some_and(|w| w.is_visible().unwrap_or(false))
}

pub fn hide(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        *HIDDEN_AT.lock().unwrap() = Some(Instant::now());
    }
}

pub fn toggle(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    // Bấm icon khi popover đang mở làm nó mất focus và tự ẩn trước; đừng mở lại ngay.
    let just_hidden = HIDDEN_AT.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    if win.is_visible().unwrap_or(false) {
        hide(app);
    } else if !just_hidden {
        show(app);
    }
}

pub fn show(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    if let Some(pos) = position(app, &win) {
        let _ = win.set_position(pos);
    }
    let _ = win.show();
    let _ = win.set_focus();
    notifications::refresh_status(app);
    let _ = app.emit("popover-shown", ());
}

/// Căn giữa dưới icon, không tràn khỏi màn hình chứa icon.
fn position(app: &AppHandle, win: &WebviewWindow) -> Option<LogicalPosition<f64>> {
    let rect = app.tray_by_id(tray::ID)?.rect().ok()??;
    let (pos, size) = (rect.position.to_physical::<f64>(1.0), rect.size.to_physical::<f64>(1.0));
    let center = pos.x + size.width / 2.0;
    let monitor = win.available_monitors().ok()?.into_iter().find(|m| {
        let (p, s) = (m.position(), m.size());
        let (x, y) = (p.x as f64, p.y as f64);
        (x..x + s.width as f64).contains(&center) && (y - 1.0..y + s.height as f64).contains(&pos.y)
    })?;
    let scale = monitor.scale_factor();
    let width = win.outer_size().ok()?.width as f64 / win.scale_factor().ok()?;
    let left = monitor.position().x as f64 / scale;
    let right = left + monitor.size().width as f64 / scale;
    let x = (center / scale - width / 2.0).min(right - width - MARGIN).max(left + MARGIN);
    Some(LogicalPosition::new(x, (pos.y + size.height) / scale + 4.0))
}
