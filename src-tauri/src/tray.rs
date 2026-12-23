use crate::state::AppState;
use crate::{main_window, popover, set_autostart, set_paused};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;

pub const ID: &str = "main";

struct Checks {
    notify: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let home = MenuItem::with_id(app, "home", "Mở Daily News", true, None::<&str>)?;
    let deck = MenuItem::with_id(app, "deck", "Mở Daily Deck", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Cài đặt…", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "Cập nhật ngay", true, None::<&str>)?;
    let notify = CheckMenuItem::with_id(app, "notify", "Thông báo tin nổi bật", true, true, None::<&str>)?;
    let autostart = CheckMenuItem::with_id(app, "autostart", "Mở cùng máy", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát Daily News", true, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[&home, &deck, &sync, &sep()?, &notify, &autostart, &settings, &sep()?, &quit])?;
    app.manage(Checks { notify, autostart });
    refresh(app);

    TrayIconBuilder::with_id(ID)
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("Daily News")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            tab @ ("deck" | "settings") => log(main_window::open(app, tab)),
            "home" => main_window::open_home(app),
            "sync" => app.state::<AppState>().wake.notify_one(),
            "notify" => {
                let paused = app.state::<AppState>().paused();
                log(set_paused(app.clone(), !paused));
            }
            "autostart" => {
                let on = app.autolaunch().is_enabled().unwrap_or(false);
                log(set_autostart(app.clone(), !on));
                refresh(app);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Down, .. } = event {
                popover::toggle(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Đồng bộ dấu tích trong menu với trạng thái thật.
pub fn refresh(app: &AppHandle) {
    let checks = app.state::<Checks>();
    let _ = checks.notify.set_checked(!app.state::<AppState>().paused());
    let _ = checks.autostart.set_checked(app.autolaunch().is_enabled().unwrap_or(false));
}

fn log(r: Result<(), String>) {
    if let Err(e) = r {
        eprintln!("menu: {e}");
    }
}
