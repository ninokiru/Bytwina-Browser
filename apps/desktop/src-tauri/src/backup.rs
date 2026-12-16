//! Sao lưu và khôi phục cơ sở dữ liệu.
//!
//! Ba quyết định thiết kế, ghi lại vì cả ba đều trái với cách làm hiển nhiên:
//!
//! 1. **`VACUUM INTO` thay vì tính năng `backup` của rusqlite.** `backup` nằm sau
//!    feature `backup` mà Cargo.toml không bật; `VACUUM INTO` có sẵn từ SQLite 3.27
//!    (bản bundled là 3.54) và còn cho ra tệp đã nén gọn, không có trang rác.
//! 2. **Chỉ ghi vào thư mục riêng của ứng dụng.** Người dùng không nhập đường dẫn,
//!    nên không có đường nào để lọt `..` hay một vị trí ngoài ý.
//! 3. **Khôi phục deferred tới lần khởi động sau.** Đang chạy thì kết nối SQLite
//!    còn mở, và SQLite không định nghĩa hành vi "thay tệp CSDL underneath" một
//!    cách an toàn. Ta ghi một marker; `db::open` áp dụng trước khi mở kết nối.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::db::Db;

/// Tên marker báo "khôi phục chờ lần khởi động sau"; chứa tên tệp bản lưu.
pub const PENDING_FILE: &str = "pending-restore.txt";

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub bytes: u64,
    /// Giây từ epoch theo thời gian sửa tệp gần nhất.
    pub modified_at: i64,
}

pub fn dir(app_data: &Path) -> PathBuf {
    app_data.join("backups")
}

/// Tên bản lưu do ta sinh ra: `bytwina-<unix giây>.db`.
fn stamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `VACUUM main INTO` cần tệp đích CHƯA tồn tại (hoặc rỗng) theo tài liệu SQLite,
/// nên nếu trùng tên thì xóa trước. Trả về số byte của tệp vừa ghi.
pub fn create(db: &Db, app_data: &Path) -> Result<BackupInfo, String> {
    create_named(db, app_data, format!("bytwina-{}.db", stamp()))
}

fn create_named(db: &Db, app_data: &Path, name: String) -> Result<BackupInfo, String> {
    let to = dir(app_data);
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let path = to.join(&name);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    // execute chứ không phải execute_batch: batch không truyền được tham số.
    db.vacuum_into(&path)?;
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(BackupInfo {
        name: file_name(&path),
        bytes,
        modified_at: stamp(),
    })
}

/// Chu kỳ tự động sao lưu: 24 giờ. Giữ tối đa 5 bản tự động.
const AUTO_INTERVAL_SECS: i64 = 24 * 60 * 60;
const AUTO_KEEP: usize = 5;
const AUTO_PREFIX: &str = "bytwina-auto-";

/// Tuổi (giây) của bản tự động mới nhất; None khi chưa có bản tự động nào.
fn latest_auto_age_secs(app_data: &Path) -> Option<i64> {
    let newest = list(app_data)
        .into_iter()
        .filter(|b| b.name.starts_with(AUTO_PREFIX))
        .map(|b| b.modified_at)
        .max()?;
    Some(stamp() - newest)
}

/// Sao lưu tự động theo định kỳ, gọi mỗi lần khởi động sau khi mở CSDL:
/// bản tự động mới nhất còn dưới một ngày thì không làm gì, ngược lại tạo bản
/// mới và xóa các bản tự động cũ vượt hạn mức. Lỗi trả về nhưng không phá
/// ứng dụng — mất một lượt sao lưu vẫn tốt hơn chết vì lỗi lưu trữ.
pub fn auto(db: &Db, app_data: &Path) -> Result<Option<BackupInfo>, String> {
    if let Some(age) = latest_auto_age_secs(app_data) {
        if age < AUTO_INTERVAL_SECS {
            return Ok(None);
        }
    }
    let info = create_named(db, app_data, format!("{AUTO_PREFIX}{}.db", stamp()))?;
    // Xóa bản tự động cũ nhất trước; chỉ chạm tệp mang tiền tố tự động.
    let mut autos: Vec<BackupInfo> = list(app_data)
        .into_iter()
        .filter(|b| b.name.starts_with(AUTO_PREFIX))
        .collect();
    if autos.len() > AUTO_KEEP {
        autos.sort_by_key(|b| b.modified_at);
        for old in autos.drain(..autos.len() - AUTO_KEEP) {
            let _ = delete(app_data, &old.name);
        }
    }
    Ok(Some(info))
}

pub fn list(app_data: &Path) -> Vec<BackupInfo> {
    let Ok(entries) = std::fs::read_dir(dir(app_data)) else {
        return Vec::new();
    };
    let mut out: Vec<BackupInfo> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()) != Some("db") {
                return None;
            }
            let meta = path.metadata().ok()?;
            let modified_at = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            Some(BackupInfo {
                name: file_name(&path),
                bytes: meta.len(),
                modified_at,
            })
        })
        .collect();
    // Mới nhất trước; clippy bắt sort_by_key nên đảo thứ tự bằng Reverse.
    out.sort_by_key(|b| std::cmp::Reverse(b.modified_at));
    out
}

pub fn delete(app_data: &Path, name: &str) -> Result<(), String> {
    let path = safe_path(app_data, name)?;
    std::fs::remove_file(&path).map_err(|e| e.to_string())
}

/// Ghi marker: việc nặng để dành cho `apply_pending` lúc khởi động.
pub fn request_restore(app_data: &Path, name: &str) -> Result<(), String> {
    let path = safe_path(app_data, name)?;
    if !path.is_file() {
        return Err("bản lưu không tồn tại".into());
    }
    std::fs::write(app_data.join(PENDING_FILE), name).map_err(|e| e.to_string())
}

/// Đọc và xóa marker. Gọi một lần trước khi mở kết nối SQLite.
pub fn take_pending(app_data: &Path) -> Option<String> {
    let marker = app_data.join(PENDING_FILE);
    let name = std::fs::read_to_string(&marker).ok()?;
    let _ = std::fs::remove_file(&marker);
    let name = name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    Some(name)
}

/// Áp dụng bản lưu đang chờ: sao CSDL hiện tại (kèm WAL/SHM nếu có) sang thư mục
/// an toàn rồi đè bản lưu vào. Mọi lỗi chỉ được ghi nhật ký — ứng dụng vẫn phải
/// khởi động được với dữ liệu cũ hoặc mới, không bao giờ chết vì khôi phục dở.
pub fn apply_pending(app_data: &Path) -> Option<String> {
    let name = take_pending(app_data)?;
    let backup = match safe_path(app_data, &name) {
        Ok(p) if p.is_file() => p,
        _ => {
            crate::diagnostics::log("error", "bản lưu chờ khôi phục không tồn tại");
            return None;
        }
    };
    let live = app_data.join("bytwina.db");
    let safety = app_data.join(format!("pre-restore-{}", stamp()));
    if live.exists() {
        if std::fs::create_dir_all(&safety).is_err() {
            crate::diagnostics::log("error", "không tạo được thư mục an toàn trước khôi phục");
            return None;
        }
        for suffix in ["", "-wal", "-shm"] {
            let from = app_data.join(format!("bytwina.db{suffix}"));
            if from.is_file() {
                let _ = std::fs::copy(&from, safety.join(format!("bytwina.db{suffix}")));
            }
        }
    }
    if std::fs::copy(&backup, &live).is_err() {
        crate::diagnostics::log("error", "không chép được bản lưu vào CSDL");
        return None;
    }
    // Bản lưu không có WAL đi kèm; xóa WAL/SHM cũ của CSDL đang thay để SQLite
    // không ghép trang từ hai bản khác nhau.
    for suffix in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(app_data.join(format!("bytwina.db{suffix}")));
    }
    crate::diagnostics::log("info", "đã khôi phục CSDL từ bản lưu");
    Some(name)
}

/// Tên tệp bản lưu phải là một cái tên trần, không đường dẫn, không `..`, kết thúc
/// bằng `.db`. Đây là chuỗi đến từ frontend nên vẫn phải kiểm tra dù đã ký tên.
fn safe_path(app_data: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    let ok = !trimmed.is_empty()
        && !trimmed.contains('/')
        && !trimmed.contains('\\')
        && !trimmed.contains(':')
        && trimmed != "."
        && trimmed != ".."
        && trimmed.ends_with(".db");
    if !ok {
        return Err("tên bản lưu không hợp lệ".into());
    }
    Ok(dir(app_data).join(trimmed))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "bytwina-backup-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&base);
        base
    }

    /// Mở CSDL thật bằng đúng đường dẫn production: `db::open` cũng áp dụng bản
    /// lưu đang chờ, nên test đi qua cùng một cửa như lúc bật ứng dụng.
    fn db_in(dir: &Path) -> Db {
        crate::db::open(dir.to_path_buf()).expect("mở CSDL cho test thất bại")
    }

    #[test]
    fn rejects_paths_and_odd_names() {
        let d = temp_dir("name");
        assert!(safe_path(&d, "../evil.db").is_err());
        assert!(safe_path(&d, "a/b.db").is_err());
        assert!(safe_path(&d, "C:\\Windows\\x.db").is_err());
        assert!(safe_path(&d, "note.txt").is_err());
        assert!(safe_path(&d, "").is_err());
        assert!(safe_path(&d, "bytwina-1.db").is_ok());
    }

    #[test]
    fn backup_then_list_and_delete() {
        let d = temp_dir("roundtrip");
        let db = db_in(&d);
        db.set_setting("homeUrl", "https://example.test/").unwrap();
        let info = create(&db, &d).expect("tạo bản lưu thất bại");
        assert!(info.bytes > 0, "bản lưu rỗng: {info:?}");
        let names: Vec<String> = list(&d).iter().map(|b| b.name.clone()).collect();
        assert!(names.contains(&info.name));
        delete(&d, &info.name).unwrap();
        assert!(!list(&d).iter().any(|b| b.name == info.name));
    }

    #[test]
    fn pending_restore_is_applied_when_the_database_opens_next() {
        let d = temp_dir("restore");
        let db = db_in(&d);
        db.set_setting("homeUrl", "https://old.test/").unwrap();
        let info = create(&db, &d).unwrap();
        db.set_setting("homeUrl", "https://new.test/").unwrap();
        drop(db);

        request_restore(&d, &info.name).unwrap();
        // Đánh dấu chưa đủ: dữ liệu vẫn là bản mới cho tới khi mở lại.
        assert!(d.join(PENDING_FILE).exists());

        let after = db_in(&d);
        assert_eq!(
            after.get_setting("homeUrl").unwrap().as_deref(),
            Some("https://old.test/")
        );
        drop(after);
        assert!(!d.join(PENDING_FILE).exists());
        // CSDL trước khi khôi phục phải còn bản an toàn, phòng khi khôi phục sai.
        assert!(std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("pre-restore-")));
    }

    #[test]
    fn pending_marker_is_consumed_once() {
        let d = temp_dir("marker");
        std::fs::write(d.join(PENDING_FILE), "bytwina-1.db").unwrap();
        assert_eq!(take_pending(&d).as_deref(), Some("bytwina-1.db"));
        assert_eq!(take_pending(&d), None);
    }

    #[test]
    fn missing_backup_is_not_applied() {
        let d = temp_dir("missing");
        std::fs::write(d.join(PENDING_FILE), "khong-ton-tai.db").unwrap();
        assert_eq!(apply_pending(&d), None);
        // Marker đã bị lấy đi, lần khởi động sau không thử lại vô ích.
        assert!(!d.join(PENDING_FILE).exists());
    }

    #[test]
    fn auto_backup_creates_and_prunes() {
        let d = temp_dir("auto");
        let db = db_in(&d);
        // Chưa có bản tự động nào: chạy ngay.
        let first = auto(&db, &d).unwrap().expect("lượt đầu phải tạo bản");
        assert!(first.name.starts_with("bytwina-auto-"), "{}", first.name);
        // Chạy lại ngay sau đó: dưới 24h, không tạo thêm.
        assert!(auto(&db, &d).unwrap().is_none());
        // Giả mạo các bản cũ quá hạn mức qua thời gian sửa tệp.
        for age in 1..=6 {
            let p = d
                .join("backups")
                .join(format!("bytwina-auto-{}.db", 1000 + age));
            std::fs::write(&p, b"x").unwrap();
            let old = std::time::SystemTime::now()
                - std::time::Duration::from_secs(24 * 60 * 60 * age as u64);
            filetime_set(&p, old);
        }
        // Lùi mốc bản thật đầu tiên xuống 2 ngày để nó không chặn lượt auto sau.
        let old_two_days =
            std::time::SystemTime::now() - std::time::Duration::from_secs(48 * 60 * 60);
        filetime_set(&d.join("backups").join(first.name), old_two_days);
        auto(&db, &d).unwrap().expect("bản cũ quá 24h -> tạo bản mới");
        let autos: Vec<_> = list(&d)
            .into_iter()
            .filter(|b| b.name.starts_with("bytwina-auto-"))
            .collect();
        assert_eq!(autos.len(), AUTO_KEEP, "giữ đúng hạn mức: {autos:?}");
        std::fs::remove_dir_all(&d).ok();
    }

    /// Đặt thời gian sửa tệp (Windows: SetFileTime; nền khác: không làm gì).
    fn filetime_set(p: &Path, t: std::time::SystemTime) {
        #[cfg(windows)]
        {
            use windows::core::PCWSTR;
            use windows::Win32::Storage::FileSystem::*;
            let secs = t
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            // FILETIME: 100ns kể từ 1601-01-01 (lệch 11.644.473.600 giây).
            let ft100 = (secs + 11_644_473_600) * 10_000_000;
            let ft = windows::Win32::Foundation::FILETIME {
                dwLowDateTime: (ft100 & 0xFFFF_FFFF) as u32,
                dwHighDateTime: ((ft100 >> 32) & 0xFFFF_FFFF) as u32,
            };
            let wide: Vec<u16> = p
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                let h = CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    FILE_WRITE_ATTRIBUTES.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
                .unwrap();
                let _ = SetFileTime(h, None, None, Some(&ft));
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (p, t);
        }
    }
}
