//! Gắn `AcceleratorKeyPressed` cho webview nội dung.
//!
//! Event nằm trên `ICoreWebView2Controller` (cùng chỗ với `MoveFocusRequested`),
//! không nằm trên `ICoreWebView2` như phần lớn hook khác trong dự án này.
//!
//! Đặt `Handled = TRUE` là bắt buộc, không chỉ để trang không thấy phím: nếu
//! không đặt, `keydown` vẫn tới trang và `SHORTCUT_FORWARD_JS` sẽ chuyển lại
//! đúng tổ hợp đó — bấm `Ctrl+T` một lần mở hai tab.

#![cfg(target_os = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;

use tauri::{AppHandle, Emitter, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2AcceleratorKeyPressedEventArgs, ICoreWebView2AcceleratorKeyPressedEventHandler,
    ICoreWebView2Controller, COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
};
use webview2_com::{AcceleratorKeyPressedEventHandler, EventClosure};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;

use crate::accelerators;

/// `VK_*` của phím bổ trợ. Dùng số trực tiếp để không phải nhập thêm hằng số.
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;

// Handler + token đăng ký, giữ theo nhãn webview: interface COM của windows 0.62
// không `Send`/`Sync` nên phải nằm trong `thread_local` của luồng UI.
thread_local! {
    static REGISTRATIONS: RefCell<
        HashMap<String, (ICoreWebView2AcceleratorKeyPressedEventHandler, i64)>,
    > = RefCell::new(HashMap::new());
}

/// Phím bổ trợ đang được giữ, hỏi thẳng hàng đợi message của luồng UI.
///
/// `AcceleratorKeyPressed` chỉ cho biết mã phím và trạng thái vật lý (có `Alt`,
/// không có `Ctrl`/`Shift`), nên `Ctrl` và `Shift` phải đọc bằng `GetKeyState`.
/// Bit cao của giá trị trả về = phím đang xuống.
fn held(vk: i32) -> bool {
    unsafe { GetKeyState(vk) < 0 }
}

/// Đăng ký cho MỘT webview vừa tạo (gọi cùng chỗ với các hook khác trong
/// `browser::ensure_webview`).
pub fn attach(app: &AppHandle, webview: &Webview<tauri::Wry>) {
    let label = webview.label().to_string();
    let app = app.clone();
    let _ = webview.with_webview(move |pv| {
        let controller = pv.controller();
        // Tab ngủ rồi mở lại, hoặc attach lặp: bỏ đăng ký cũ để một lần bấm chỉ
        // bắn một event.
        if let Some((_, old_token)) = REGISTRATIONS.with(|r| r.borrow_mut().remove(&label)) {
            let _ = unsafe { controller.remove_AcceleratorKeyPressed(old_token) };
        }

        let closure_app = app.clone();
        let closure_label = label.clone();
        let closure: EventClosure<
            Option<ICoreWebView2Controller>,
            Option<ICoreWebView2AcceleratorKeyPressedEventArgs>,
        > = Box::new(move |_sender, args| {
            let Some(args) = args else { return Ok(()) };
            // Callback chạy trên luồng UI: chỉ đọc trạng thái và phát sự kiện,
            // không I/O, không chờ gì.
            if let Err(e) = unsafe { on_key(&args, &closure_app) } {
                log::debug!("[{closure_label}] AcceleratorKeyPressed: {e}");
            }
            Ok(())
        });

        let handler = AcceleratorKeyPressedEventHandler::create(closure);
        let mut token: i64 = 0;
        match unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) } {
            Ok(()) => {
                REGISTRATIONS.with(|r| {
                    r.borrow_mut().insert(label.clone(), (handler, token));
                });
            }
            Err(e) => log::error!("[{label}] đăng ký AcceleratorKeyPressed thất bại: {e}"),
        }
    });
}

unsafe fn on_key(
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
    app: &AppHandle,
) -> windows::core::Result<()> {
    // Giá trị khởi tạo chỉ để có chỗ ghi; lỗi đọc thì `?` trả về ngay bên dưới.
    let mut kind: COREWEBVIEW2_KEY_EVENT_KIND = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
    args.KeyEventKind(&mut kind)?;
    // Nhận cả phím hệ thống: `Alt+←/→/Home` đi qua `WM_SYSKEYDOWN`.
    if kind.0 != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN.0
        && kind.0 != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN.0
    {
        return Ok(());
    }

    let mut vk: u32 = 0;
    args.VirtualKey(&mut vk)?;
    let ctrl = held(VK_CONTROL);
    let shift = held(VK_SHIFT);
    let alt = held(VK_MENU);
    let Some(shortcut) = accelerators::shortcut_for(vk, ctrl, shift, alt) else {
        return Ok(());
    };

    // Chặn trước khi WebView2 chuyển phím cho trang (xem đầu tệp).
    args.SetHandled(true)?;
    let _ = app.emit_to("toolbar", "browser://key", shortcut.payload());
    Ok(())
}
