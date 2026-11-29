//! Điểm nối COM cho trang lỗi: nghe `NavigationCompleted` của từng webview tab.
//!
//! `NavigationCompleted` bắn cho cả lần tải thành công, nên chỉ xử lý khi
//! `IsSuccess` là FALSE và lỗi không phải "bị huỷ" (xem `errors::should_report`).
//! Handler cài trên `ICoreWebView2` gốc (có từ runtime 0.9.430), không cần cast
//! giao diện mới.
#![cfg(target_os = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;

use tauri::{AppHandle, Manager, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2NavigationCompletedEventArgs,
    ICoreWebView2NavigationCompletedEventHandler, COREWEBVIEW2_WEB_ERROR_STATUS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET,
    COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE, COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
    COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN,
};
use webview2_com::{take_pwstr, EventClosure, NavigationCompletedEventHandler};
use windows::core::{BOOL, PWSTR};

use crate::errors;

// Handler + token đăng ký, giữ theo nhãn webview (interface COM không `Send`).
thread_local! {
    static REGISTRATIONS: RefCell<
        HashMap<String, (ICoreWebView2NavigationCompletedEventHandler, i64)>,
    > = RefCell::new(HashMap::new());
}

/// Gắn cho MỘT webview tab vừa tạo, cùng chỗ với các hook khác.
pub fn attach(app: &AppHandle, webview: &Webview<tauri::Wry>) {
    let label = webview.label().to_string();
    let app = app.clone();
    let _ = webview.with_webview(move |pv| {
        let Ok(core) = (unsafe { pv.controller().CoreWebView2() }) else {
            log::error!("[{label}] không lấy được ICoreWebView2 cho trang lỗi");
            return;
        };
        // Tab ngủ rồi mở lại, hoặc attach lặp: một lần tải chỉ hiện lỗi một lần.
        if let Some((_, old_token)) = REGISTRATIONS.with(|r| r.borrow_mut().remove(&label)) {
            let _ = unsafe { core.remove_NavigationCompleted(old_token) };
        }

        // Interface COM là con trỏ đếm tham chiếu: clone để closure `move` giữ bản
        // riêng, dòng đăng ký bên dưới vẫn dùng được bản gốc.
        let core_events = core.clone();
        let closure_app = app.clone();
        let closure_label = label.clone();
        let closure: EventClosure<
            Option<ICoreWebView2>,
            Option<ICoreWebView2NavigationCompletedEventArgs>,
        > = Box::new(move |_sender, args| {
            let Some(args) = args else { return Ok(()) };
            // Callback chạy trên luồng UI: chỉ đọc trạng thái và gọi eval
            // (bất đồng bộ), không I/O, không chờ gì.
            if let Err(e) =
                unsafe { on_completed(&args, &core_events, &closure_app, &closure_label) }
            {
                log::debug!("[{closure_label}] NavigationCompleted: {e}");
            }
            Ok(())
        });

        let handler = NavigationCompletedEventHandler::create(closure);
        let mut token: i64 = 0;
        if let Err(e) = unsafe { core.add_NavigationCompleted(&handler, &mut token) } {
            log::error!("[{label}] đăng ký NavigationCompleted thất bại: {e}");
            return;
        }
        REGISTRATIONS.with(|r| {
            r.borrow_mut().insert(label.clone(), (handler, token));
        });
    });
}

/// Đọc kết quả tải và hiện trang lỗi khi cần.
unsafe fn on_completed(
    args: &ICoreWebView2NavigationCompletedEventArgs,
    core: &ICoreWebView2,
    app: &AppHandle,
    label: &str,
) -> windows::core::Result<()> {
    let mut ok = BOOL::default();
    args.IsSuccess(&mut ok)?;
    if ok.as_bool() {
        return Ok(());
    }
    let mut status: COREWEBVIEW2_WEB_ERROR_STATUS = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
    args.WebErrorStatus(&mut status)?;

    let mut uri = PWSTR::null();
    core.Source(&mut uri)?;
    let url = take_pwstr(uri);

    let canceled = status.0 == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED.0;
    if !errors::should_report(&url, canceled) {
        return Ok(());
    }
    show_page(app, label, &url, &status);
    Ok(())
}

/// Lần tải này bị chính sách chặn để hỏi người dùng (`browser::http_gate`).
///
/// Huỷ điều hướng trong `on_navigation` cũng sinh một `NavigationCompleted` thất
/// bại, nên không có cổng này thì người dùng vừa thấy hộp thoại HTTP vừa thấy
/// trang lỗi cho đúng URL đang chờ trả lời.
fn blocked_pending_permission(app: &AppHandle, url: &str) -> bool {
    let Ok(parsed) = tauri::Url::parse(url) else {
        return false;
    };
    if !crate::navigation::http_needs_permission(&parsed) {
        return false;
    }
    app.try_state::<crate::navigation::HttpGuard>()
        .is_some_and(|guard| !guard.allows(&parsed))
}

/// Thay nội dung tài liệu bằng trang lỗi (xem vì sao không dùng `NavigateToString`
/// ở đầu `errors.rs`).
fn show_page(app: &AppHandle, label: &str, url: &str, status: &COREWEBVIEW2_WEB_ERROR_STATUS) {
    if blocked_pending_permission(app, url) {
        return;
    }
    let Some(webview) = app.get_webview(label) else {
        return;
    };
    let html = errors::page_html(url, detail_of(status));
    // JSON là tập con của JavaScript: dùng nó để tạo chuỗi literal, không tự
    // ghép nháy (URL do trang quyết định, có thể chứa `"` hoặc `\`).
    let (Ok(markup), Ok(title)) = (
        serde_json::to_string(&html),
        serde_json::to_string(errors::TITLE),
    ) else {
        return;
    };
    let script = format!(
        "(function(){{document.documentElement.innerHTML={markup};document.title={title};}})();"
    );
    if let Err(e) = webview.eval(&script) {
        log::error!("[{label}] không hiện được trang lỗi: {e}");
    }
}

/// Lý do ngắn theo mã lỗi WebView2 (chỉ những mã người dùng cần biết).
fn detail_of(status: &COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
    let code = status.0;
    if code == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED.0 {
        return "Không tìm thấy máy chủ: tên miền không phân giải được.";
    }
    if code == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT.0 {
        return "Máy chủ không trả lời: quá thời gian chờ.";
    }
    if code == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT.0
        || code == COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE.0
        || code == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED.0
        || code == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET.0
        || code == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED.0
    {
        return "Không kết nối được tới máy chủ.";
    }
    if code == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID.0
        || code == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED.0
    {
        return "Chứng chỉ bảo mật của trang không hợp lệ.";
    }
    "Không tải được nội dung trang."
}
