//! Cửa sổ chính (Deck, Đã lưu, Tìm kiếm, Cài đặt). Chỉ tồn tại khi đang mở, để app chạy nền vẫn nhẹ.

use crate::popover;
use crate::state::AppState;
use daily_news_core::deck;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Phần màn hình cửa sổ chiếm khi mở, trừ Dock và thanh menu.
const FILL: f64 = 0.94;
const TITLE_BAR: f64 = 28.0;
const LABEL: &str = "main";
const TABS: &[&str] = &["deck", "radar", "saved", "search", "settings"];

pub fn open(app: &AppHandle, tab: &str) -> Result<(), String> {
    if !TABS.contains(&tab) {
        return Err("Mục không tồn tại".into());
    }
    popover::hide(app);
    if show(app) {
        return app.emit_to(LABEL, "navigate", tab).map_err(crate::err);
    }
    let (x, y, width, height) = frame(app);
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(format!("index.html#{tab}").into()))
        .title("Daily News")
        .inner_size(width, height)
        .position(x, y)
        .min_inner_size(400.0, 600.0)
        .build()
        .map_err(crate::err)?;
    let _ = win.set_focus();
    Ok(())
}

/// Đưa cửa sổ đang mở lên trước. Trả về `false` nếu chưa mở.
pub fn show(app: &AppHandle) -> bool {
    let Some(win) = app.get_webview_window(LABEL) else { return false };
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    true
}

/// Mở cửa sổ ở mục hợp lý nhất: Deck khi còn thẻ, Radar khi đã xem hết.
pub fn open_home(app: &AppHandle) {
    if show(app) {
        return popover::hide(app);
    }
    let left = deck::remaining(&app.state::<AppState>().store(), chrono::Local::now().naive_local());
    let tab = if matches!(left, Ok(Some(0))) { "radar" } else { "deck" };
    if let Err(e) = open(app, tab) {
        eprintln!("không mở được cửa sổ: {e}");
    }
}

/// Sau khi chạy nền, lần mở app đầu tiên đôi khi chỉ kích hoạt app mà macOS không gửi `Reopen`,
/// nên lần kích hoạt đầu tiên không kèm cửa sổ nào cũng được coi là yêu cầu mở app.
#[cfg(target_os = "macos")]
pub fn open_on_first_activation(app: &AppHandle) {
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSString};
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    let started = Instant::now();
    let done = Cell::new(false);
    let app = app.clone();
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
        // Kích hoạt ngay lúc khởi động là của hệ thống, không phải do người dùng.
        if done.get() || started.elapsed() < Duration::from_millis(500) || popover::is_visible(&app) {
            return;
        }
        done.set(true);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            // Nhường cho `Reopen` nếu nó có đến.
            tokio::time::sleep(Duration::from_millis(300)).await;
            let main = app.clone();
            let _ = main.run_on_main_thread(move || {
                if app.get_webview_window(LABEL).is_none() && !popover::is_visible(&app) {
                    open_home(&app);
                }
            });
        });
    });
    let name = NSString::from_str("NSApplicationDidBecomeActiveNotification");
    // SAFETY: AppKit gửi thông báo này trên main thread, nơi block được tạo. Observer sống suốt đời app.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(&name), None, None, &block)
    };
    std::mem::forget(observer);
}

/// Vị trí và kích thước (điểm) để cửa sổ gần kín màn hình đang có con trỏ chuột.
fn frame(app: &AppHandle) -> (f64, f64, f64, f64) {
    let cursor = app.cursor_position().ok().and_then(|c| app.monitor_from_point(c.x, c.y).ok().flatten());
    let Some(m) = cursor.or_else(|| app.primary_monitor().ok().flatten()) else {
        return (80.0, 60.0, 1100.0, 760.0);
    };
    let (area, scale) = (m.work_area(), m.scale_factor());
    let (w, h) = (area.size.width as f64 / scale, area.size.height as f64 / scale);
    let (width, height) = (w * FILL, h * FILL);
    let x = area.position.x as f64 / scale + (w - width) / 2.0;
    let y = area.position.y as f64 / scale + (h - height) / 2.0;
    (x, y, width, height - TITLE_BAR)
}
