//! Thông báo gốc của macOS. Dùng thẳng UserNotifications vì plugin của Tauri
//! không báo lại khi người dùng bấm vào thông báo trên desktop.

#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(target_os = "macos")]
mod mac {
    use crate::{main_window, popover, state};
    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{define_class, msg_send, AnyThread, DefinedClass};
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::*;
    use std::ptr::NonNull;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use tauri::AppHandle;
    use tokio::sync::oneshot;

    static DENIED: AtomicBool = AtomicBool::new(false);

    define_class!(
        // SAFETY: NSObject không đặt yêu cầu gì cho lớp con, và lớp này không cài Drop.
        #[unsafe(super(NSObject))]
        #[name = "DailyNewsNotificationDelegate"]
        #[ivars = AppHandle]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &DynBlock<dyn Fn()>,
            ) {
                let id = response.notification().request().identifier().to_string();
                let app = self.ivars().clone();
                let main = app.clone();
                let _ = main.run_on_main_thread(move || clicked(&app, &id));
                done.call(());
            }

            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                done.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }
        }
    );

    fn clicked(app: &AppHandle, id: &str) {
        match id.strip_prefix("story:") {
            Some(key) => {
                if let Err(e) = crate::open_by_key(app, key, false) {
                    eprintln!("mở tin từ thông báo: {e}");
                    popover::show(app);
                }
            }
            // Bản tin sáng dẫn thẳng tới xấp thẻ hôm nay.
            None => {
                if let Err(e) = main_window::open(app, "deck") {
                    eprintln!("mở deck từ thông báo: {e}");
                    popover::show(app);
                }
            }
        }
    }

    /// Ngoài gói .app (khi chạy `tauri dev`) macOS sẽ ném exception, nên phải kiểm tra trước.
    fn center() -> Option<Retained<UNUserNotificationCenter>> {
        let bundle = NSBundle::mainBundle();
        bundle.bundleIdentifier()?;
        if !bundle.bundlePath().to_string().ends_with(".app") {
            return None;
        }
        Some(UNUserNotificationCenter::currentNotificationCenter())
    }

    pub fn init(app: &AppHandle) {
        let Some(center) = center() else { return };
        let this = Delegate::alloc().set_ivars(app.clone());
        let delegate: Retained<Delegate> = unsafe { msg_send![super(this), init] };
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // Trung tâm chỉ giữ tham chiếu yếu; delegate cần sống suốt đời app.
        std::mem::forget(delegate);

        let app = app.clone();
        let done = RcBlock::new(move |_granted: Bool, _err: *mut NSError| refresh_status(&app));
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &done,
        );
    }

    pub fn denied() -> bool {
        DENIED.load(Ordering::Relaxed)
    }

    /// Người dùng có thể đổi quyền trong System Settings bất cứ lúc nào.
    pub fn refresh_status(app: &AppHandle) {
        let Some(center) = center() else { return };
        let app = app.clone();
        let done = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: macOS bảo đảm con trỏ hợp lệ trong lúc gọi block.
            let denied = unsafe { settings.as_ref() }.authorizationStatus() == UNAuthorizationStatus::Denied;
            if DENIED.swap(denied, Ordering::Relaxed) != denied {
                state::changed(&app);
            }
        });
        center.getNotificationSettingsWithCompletionHandler(&done);
    }

    pub async fn send(id: &str, title: &str, body: &str) -> Result<(), String> {
        let sent = submit(id, title, body)?;
        sent.await.map_err(|_| "macOS không phản hồi".to_string())?
    }

    /// Tách khỏi `send` để không giữ đối tượng Objective-C qua điểm await.
    fn submit(id: &str, title: &str, body: &str) -> Result<oneshot::Receiver<Result<(), String>>, String> {
        let center = center().ok_or("thông báo chỉ hoạt động trong bản .app đã đóng gói")?;
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(id), &content, None);

        let (tx, rx) = oneshot::channel();
        let tx = Mutex::new(Some(tx));
        let done = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: con trỏ là null hoặc NSError hợp lệ trong lúc gọi block.
            let result = match unsafe { error.as_ref() } {
                Some(e) => Err(e.localizedDescription().to_string()),
                None => Ok(()),
            };
            if let Some(tx) = tx.lock().ok().and_then(|mut t| t.take()) {
                let _ = tx.send(result);
            }
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
        Ok(rx)
    }
}

#[cfg(not(target_os = "macos"))]
mod other {
    use tauri::AppHandle;
    pub fn init(_: &AppHandle) {}
    pub fn denied() -> bool {
        false
    }
    pub fn refresh_status(_: &AppHandle) {}
    pub async fn send(_: &str, _: &str, _: &str) -> Result<(), String> {
        Err("chưa hỗ trợ hệ điều hành này".into())
    }
}
#[cfg(not(target_os = "macos"))]
pub use other::*;
