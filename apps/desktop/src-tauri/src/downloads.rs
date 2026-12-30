//! Trạng thái tải xuống: cấp id và giữ bản sao dữ liệu cho thanh tiến độ.
//!
//! WebView2 chỉ cho đọc `ICoreWebView2DownloadOperation` trên luồng UI, còn lệnh
//! IPC chạy ở luồng khác, nên đối tượng COM nằm trong `downloads/webview2.rs`
//! (thread-local). Tệp này chỉ giữ dữ liệu thuần (số byte, đường dẫn, trạng thái)
//! mà mọi luồng đều đọc được.

pub mod webview2;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use serde::Serialize;

/// Một lượt tải đang chạy, đủ để vẽ thanh tiến độ.
#[derive(Clone, Debug, Serialize)]
pub struct ActiveDownload {
    pub id: u32,
    pub url: String,
    /// Rỗng cho tới khi WebView2 chốt đường dẫn đích.
    pub path: String,
    pub received: i64,
    /// -1 khi máy chủ không báo dung lượng (thanh tiến độ chạy vô định).
    pub total: i64,
    /// `progressing` | `completed` | `interrupted`.
    pub state: String,
    /// Đang gián đoạn nhưng WebView2 cho phép tiếp tục (`CanResume`).
    pub can_resume: bool,
}

/// Dữ liệu dùng chung giữa luồng UI và lệnh IPC.
#[derive(Default)]
pub struct DownloadState {
    next_id: AtomicU32,
    active: Mutex<BTreeMap<u32, ActiveDownload>>,
}

impl DownloadState {
    /// Id tăng dần, bắt đầu từ 1.
    pub fn new_id(&self) -> u32 {
        self.next_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn start(&self, id: u32, url: &str, total: i64) {
        let item = ActiveDownload {
            id,
            url: url.to_string(),
            path: String::new(),
            received: 0,
            total,
            state: "progressing".to_string(),
            can_resume: false,
        };
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, item);
    }

    /// Cập nhật số byte; giữ `total` cũ khi máy chủ chưa báo dung lượng.
    pub fn progress(&self, id: u32, received: i64, total: i64) {
        let mut map = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = map.get_mut(&id) {
            item.received = received;
            if total > 0 {
                item.total = total;
            }
        }
    }

    /// Gián đoạn nhưng còn tiếp tục được: giữ lại trong danh sách để UI hiện
    /// nút "Tiếp tục"; đánh dấu `interrupted` + `can_resume` rồi phát sự kiện.
    /// Trả None nếu mục không tồn tại.
    pub fn pause(&self, id: u32, path: &str) -> Option<ActiveDownload> {
        let mut map = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let item = map.get_mut(&id)?;
        if !path.is_empty() {
            item.path = path.to_string();
        }
        item.state = "interrupted".to_string();
        item.can_resume = true;
        Some(item.clone())
    }

    /// Resume thật sự chạy (StateChanged về IN_PROGRESS): chỉ mục đang chờ
    /// Resume mới đổi về `progressing`; trả None nếu mục không ở trạng thái đó.
    pub fn resuming(&self, id: u32) -> Option<ActiveDownload> {
        let mut map = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let item = map.get_mut(&id)?;
        if item.state != "interrupted" || !item.can_resume {
            return None;
        }
        item.state = "progressing".to_string();
        item.can_resume = false;
        Some(item.clone())
    }

    pub fn get(&self, id: u32) -> Option<ActiveDownload> {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
    }

    /// Danh sách mục đang chạy, cho bảng Tải xuống mở giữa chừng.
    pub fn list(&self) -> Vec<ActiveDownload> {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect()
    }

    /// Bỏ mục khỏi danh sách đang chạy và trả bản cuối để phát sự kiện.
    pub fn finish(&self, id: u32, path: &str, state: &str) -> Option<ActiveDownload> {
        let mut map = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let mut item = map.remove(&id)?;
        if !path.is_empty() {
            item.path = path.to_string();
        }
        item.state = state.to_string();
        Some(item)
    }

    /// Tauri báo `Finished` với success=false. Trả true khi đó là gián đoạn
    /// còn tiếp tục được và chưa bị báo trước (để bỏ ghi CSDL một lần); trả
    /// false nếu đã báo trước rồi hoặc là thất bại thật. Với thất bại thật,
    /// dọn mọi mục mồ của cùng URL để danh sách không treo mãi.
    pub fn note_finished(&self, url: &str) -> bool {
        let mut map = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = map
            .values_mut()
            .find(|i| i.url == url && i.state == "interrupted" && i.can_resume)
        {
            item.can_resume = false;
            return true;
        }
        let stale: Vec<u32> = map
            .iter()
            .filter(|(_, i)| i.url == url)
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            map.remove(&id);
        }
        false
    }
}

/// Huỷ một lượt tải; bọc `webview2::cancel` để chỗ gọi không cần biết nền tảng.
pub fn cancel(app: &tauri::AppHandle, id: u32) {
    webview2::cancel(app, id);
}

/// Tiếp tục một lượt tải đang gián đoạn (mất mạng).
pub fn resume(app: &tauri::AppHandle, id: u32) {
    webview2::resume(app, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_start_at_one_and_increase() {
        let state = DownloadState::default();
        assert_eq!(state.new_id(), 1);
        assert_eq!(state.new_id(), 2);
    }

    #[test]
    fn progress_keeps_unknown_total() {
        let state = DownloadState::default();
        state.start(1, "http://a/file.zip", -1);
        state.progress(1, 512, 0);
        let item = state.get(1).expect("phải còn trong danh sách");
        assert_eq!(item.received, 512);
        assert_eq!(item.total, -1, "total 0 không ghi đè -1");
        assert_eq!(state.list().len(), 1);
    }

    #[test]
    fn finish_removes_and_keeps_path() {
        let state = DownloadState::default();
        state.start(7, "http://a/file.zip", 2048);
        state.progress(7, 2048, 2048);
        let done = state.finish(7, "C:\\Tải xuống\\file.zip", "completed");
        let done = done.expect("phải trả bản cuối");
        assert_eq!(done.state, "completed");
        assert_eq!(done.path, "C:\\Tải xuống\\file.zip");
        assert!(state.get(7).is_none());
        assert!(state.list().is_empty());
        assert!(state.finish(7, "", "interrupted").is_none());
    }

    #[test]
    fn pause_marks_resumable_and_resume_restores_progressing() {
        let state = DownloadState::default();
        state.start(3, "http://a/big.iso", 1000);
        state.progress(3, 400, 1000);
        // Gián đoạn nhưng còn tiếp tục được: mục ở lại, đánh dấu interrupted + can_resume.
        let paused = state
            .pause(3, "C:\\Tải xuống\\big.iso")
            .expect("phải có mục");
        assert_eq!(paused.state, "interrupted");
        assert!(paused.can_resume);
        assert_eq!(state.list().len(), 1);
        // resuming() (lúc StateChanged về IN_PROGRESS) trả mục về progressing.
        let resumed = state.resuming(3).expect("phải có mục");
        assert_eq!(resumed.state, "progressing");
        assert!(!resumed.can_resume);
        assert_eq!(resumed.received, 400);
        // Gọi lại lúc đang chạy bình thường: không đổi gì, trả None.
        assert!(state.resuming(3).is_none());
        // pause/resume với id không tồn tại: None, không tạo mục mới.
        assert!(state.pause(99, "").is_none());
        assert!(state.resuming(99).is_none());
        assert_eq!(state.list().len(), 1);
    }

    #[test]
    fn note_finished_skips_db_once_then_cleans_up_last_failure() {
        let state = DownloadState::default();
        state.start(5, "http://a/big.iso", 1000);
        state.pause(5, "");
        // Lần Finished đầu của Tauri (gián đoạn còn cứu được): bỏ ghi CSDL, trả true.
        assert!(state.note_finished("http://a/big.iso"));
        // Đánh dấu đã báo: không còn can_resume, nên lần Finished thứ hai ghi CSDL.
        assert!(!state.note_finished("http://a/big.iso"));
        // Thất bại thật: không trả true và dọn mục mồ của URL đó.
        state.start(6, "http://a/other.iso", 1000);
        assert!(!state.note_finished("http://a/other.iso"));
        assert!(state.list().is_empty());
        // URL lạ: không đụng gì.
        assert!(!state.note_finished("http://a/unknown.iso"));
        assert!(state.list().is_empty());
    }
}
