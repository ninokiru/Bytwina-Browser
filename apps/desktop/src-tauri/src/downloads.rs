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
}

/// Huỷ một lượt tải; bọc `webview2::cancel` để chỗ gọi không cần biết nền tảng.
pub fn cancel(app: &tauri::AppHandle, id: u32) {
    webview2::cancel(app, id);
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
}
