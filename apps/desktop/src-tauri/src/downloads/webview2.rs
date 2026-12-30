//! Cầu nối COM cho tải xuống: nghe `DownloadStarting` của từng webview tab,
//! phát tiến độ và cho phép huỷ.
//!
//! Tauri chỉ báo `Requested`/`Finished` (không có số byte), nên thanh tiến độ
//! phải đọc từ `ICoreWebView2DownloadOperation`. Handler của Tauri vẫn chạy song
//! song và vẫn là bên chốt đường dẫn đích + ghi CSDL; mô-đun này chỉ đọc.
#![cfg(target_os = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;

use tauri::{AppHandle, Emitter, Manager, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2DownloadOperation, ICoreWebView2DownloadStartingEventArgs,
    ICoreWebView2DownloadStartingEventHandler, ICoreWebView2_4,
    COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
    COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
};
use webview2_com::{
    take_pwstr, BytesReceivedChangedEventHandler, DownloadStartingEventHandler, EventClosure,
    StateChangedEventHandler,
};
use windows::core::{IUnknown, Interface, PWSTR};

use crate::downloads::{ActiveDownload, DownloadState};

/// Sự kiện gửi thanh công cụ: bắt đầu, tiến độ, kết thúc đều dùng một tên.
pub const EVENT: &str = "browser://download";

thread_local! {
    /// Handler + token theo nhãn webview (interface COM không `Send`).
    static STARTERS: RefCell<HashMap<String, (ICoreWebView2DownloadStartingEventHandler, i64)>> =
        RefCell::new(HashMap::new());
    /// Đối tượng đang tải: chỉ luồng UI giữ được, dùng để huỷ.
    static LIVE: RefCell<HashMap<u32, ICoreWebView2DownloadOperation>> =
        RefCell::new(HashMap::new());
}

/// Gắn cho MỘT webview tab vừa tạo, cùng chỗ với các hook khác.
pub fn attach(app: &AppHandle, webview: &Webview<tauri::Wry>) {
    let label = webview.label().to_string();
    let app = app.clone();
    let _ = webview.with_webview(move |pv| {
        let Ok(core) = (unsafe { pv.controller().CoreWebView2() }) else {
            log::error!("[{label}] không lấy được ICoreWebView2 cho tải xuống");
            return;
        };
        // Runtime cũ hơn WebView2 88 không có sự kiện tải xuống: bỏ qua, Tauri vẫn tải.
        let Ok(core4) = core.cast::<ICoreWebView2_4>() else {
            return;
        };
        // Tab ngủ rồi mở lại hoặc attach lặp: chỉ giữ một handler cho mỗi webview.
        if let Some((_, old_token)) = STARTERS.with(|r| r.borrow_mut().remove(&label)) {
            let _ = unsafe { core4.remove_DownloadStarting(old_token) };
        }

        let closure_app = app.clone();
        let closure: EventClosure<
            Option<ICoreWebView2>,
            Option<ICoreWebView2DownloadStartingEventArgs>,
        > = Box::new(move |_sender, args| {
            // Callback chạy trên luồng UI: chỉ đọc và phát sự kiện, không I/O.
            if let Some(args) = args {
                start(&closure_app, &args);
            }
            Ok(())
        });

        let handler = DownloadStartingEventHandler::create(closure);
        let mut token: i64 = 0;
        if let Err(e) = unsafe { core4.add_DownloadStarting(&handler, &mut token) } {
            log::error!("[{label}] add_DownloadStarting: {e}");
            return;
        }
        STARTERS.with(|r| {
            r.borrow_mut().insert(label, (handler, token));
        });
    });
}

/// Một lượt tải vừa bắt đầu: cấp id, đăng ký tiến độ + kết thúc, phát sự kiện đầu.
fn start(app: &AppHandle, args: &ICoreWebView2DownloadStartingEventArgs) {
    let Ok(op) = (unsafe { args.DownloadOperation() }) else {
        return;
    };
    let mut raw_url = PWSTR::null();
    if unsafe { op.Uri(&mut raw_url) }.is_err() {
        return;
    }
    let url = take_pwstr(raw_url);
    let mut total: i64 = 0;
    let _ = unsafe { op.TotalBytesToReceive(&mut total) };

    let state = app.state::<DownloadState>();
    let id = state.new_id();
    state.start(id, &url, total);
    if let Some(item) = state.get(id) {
        emit(app, item);
    }

    let progress_app = app.clone();
    let progress: EventClosure<Option<ICoreWebView2DownloadOperation>, Option<IUnknown>> =
        Box::new(move |sender, _| {
            if let Some(op) = sender {
                on_progress(&progress_app, id, &op);
            }
            Ok(())
        });
    let progress_handler = BytesReceivedChangedEventHandler::create(progress);
    let mut bytes_token: i64 = 0;
    if let Err(e) = unsafe { op.add_BytesReceivedChanged(&progress_handler, &mut bytes_token) } {
        log::debug!("add_BytesReceivedChanged: {e}");
    }

    let finished_app = app.clone();
    let finished: EventClosure<Option<ICoreWebView2DownloadOperation>, Option<IUnknown>> =
        Box::new(move |sender, _| {
            if let Some(op) = sender {
                on_state(&finished_app, id, &op);
            }
            Ok(())
        });
    let finished_handler = StateChangedEventHandler::create(finished);
    let mut state_token: i64 = 0;
    if let Err(e) = unsafe { op.add_StateChanged(&finished_handler, &mut state_token) } {
        log::debug!("add_StateChanged: {e}");
    }

    LIVE.with(|r| {
        r.borrow_mut().insert(id, op);
    });
}

fn on_progress(app: &AppHandle, id: u32, op: &ICoreWebView2DownloadOperation) {
    let mut received: i64 = 0;
    if unsafe { op.BytesReceived(&mut received) }.is_err() {
        return;
    }
    let mut total: i64 = 0;
    let _ = unsafe { op.TotalBytesToReceive(&mut total) };
    let state = app.state::<DownloadState>();
    state.progress(id, received, total);
    if let Some(item) = state.get(id) {
        emit(app, item);
    }
}

fn on_state(app: &AppHandle, id: u32, op: &ICoreWebView2DownloadOperation) {
    // Khởi tạo từ một hằng có sẵn thay vì `Default`: enum của crate `windows` không
    // phải lúc nào cũng implement `Default`.
    let mut raw = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
    if unsafe { op.State(&mut raw) }.is_err() {
        return;
    }
    let completed = raw == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
    let interrupted = raw == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED;
    if !completed && !interrupted {
        // IN_PROGRESS: sau Resume (hoặc lần đầu). Chỉ những mục đang chờ Resume
        // (interrupted + can_resume) mới được đưa lại "progressing"; mục đang
        // chạy bình thường thì không phát thêm sự kiện.
        let state = app.state::<DownloadState>();
        if let Some(item) = state.resuming(id) {
            emit(app, item);
        }
        return;
    }
    let mut raw_path = PWSTR::null();
    let path = if unsafe { op.ResultFilePath(&mut raw_path) }.is_ok() {
        take_pwstr(raw_path)
    } else {
        String::new()
    };
    let state = app.state::<DownloadState>();
    if interrupted {
        // Mất mạng: WebView2 vẫn giữ tệp dở và cho phép `Resume` nếu máy chủ hỗ
        // trợ Range. Khi đó giữ đối tượng COM lại và để UI chọn "Tiếp tục".
        // BOOL của Win32 là i32: khởi tạo 0 = false, đọc raw != 0.
        // BOOL của windows-result là newtype: `BOOL(0)` = false, `as_bool()` đọc.
        let mut can = windows::core::BOOL(0);
        let can_resume = unsafe { op.CanResume(&mut can) }.is_ok() && can.as_bool();
        if can_resume {
            // Nếu Tauri đã báo Finished cho lượt gián đoạn này trước khi ta tới
            // đây thì mục đã bị dọn (state.get ở trên trả None): khi đó không
            // giữ COM lại vì chẳng còn nút nào sẽ gọi Resume.
            if let Some(item) = state.pause(id, &path) {
                emit(app, item);
                return;
            }
        }
    }
    let state_name = if completed {
        "completed"
    } else {
        "interrupted"
    };
    if let Some(item) = state.finish(id, &path, state_name) {
        emit(app, item);
    }
    // Bỏ tham chiếu cuối: callback đang chạy nên đối tượng vẫn sống tới hết hàm.
    LIVE.with(|r| {
        r.borrow_mut().remove(&id);
    });
}

fn emit(app: &AppHandle, item: ActiveDownload) {
    let _ = app.emit_to("toolbar", EVENT, item);
}

/// Tiếp tục một lượt tải đang gián đoạn. `Resume()` phải chạy trên luồng UI
/// (đối tượng COM nằm trong `LIVE` ở thread-local), nên lệnh IPC xếp việc rồi
/// trả về; UI cập nhật qua sự kiện `browser://download`.
pub fn resume(app: &AppHandle, id: u32) {
    let _ = app.run_on_main_thread(move || {
        LIVE.with(|r| {
            if let Some(op) = r.borrow().get(&id) {
                if let Err(e) = unsafe { op.Resume() } {
                    log::debug!("download {id} Resume: {e}");
                }
            }
        });
        // Không tự đổi state ở đây: StateChanged(IN_PROGRESS) / BytesReceived sẽ
        // làm việc đó khi Resume thật sự chạy, còn nếu Resume() bị từ chối thì
        // UI vẫn thấy nút "Tiếp tục" thay vì kẹt ở thanh tiến độ ảo.
    });
}

/// Huỷ một lượt tải. `Cancel()` phải chạy trên luồng UI, nơi giữ đối tượng COM,
/// nên lệnh IPC chỉ xếp việc rồi trả về ngay; giao diện cập nhật qua sự kiện.
pub fn cancel(app: &AppHandle, id: u32) {
    let _ = app.run_on_main_thread(move || {
        LIVE.with(|r| {
            if let Some(op) = r.borrow().get(&id) {
                if let Err(e) = unsafe { op.Cancel() } {
                    log::debug!("download {id} Cancel: {e}");
                }
            }
        });
    });
}
