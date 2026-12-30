//! Cầu FFI nhỏ tới module C++ `native/win_version.cpp`.
//!
//! Chỉ dùng cho thông tin chẩn đoán (phiên bản Windows thật, không bị
//! `GetVersionEx` đánh lừa bởi manifest tương thích). Không có dữ liệu người
//! dùng nào đi qua ranh giới này.

#[cfg(target_os = "windows")]
mod sys {
    use std::os::raw::c_int;

    extern "C" {
        fn bytwina_windows_version(major: *mut u32, minor: *mut u32, build: *mut u32) -> c_int;
    }

    pub fn windows_version() -> Option<(u32, u32, u32)> {
        let (mut major, mut minor, mut build) = (0u32, 0u32, 0u32);
        // SAFETY: ba con trỏ đều trỏ tới biến cục bộ còn sống; hàm C chỉ ghi
        // ba số nguyên và không lưu con trỏ lại.
        let rc = unsafe { bytwina_windows_version(&mut major, &mut minor, &mut build) };
        (rc == 0).then_some((major, minor, build))
    }
}

/// Chuỗi phiên bản Windows cho phần chẩn đoán, ví dụ `Windows 11 (10.0.26100)`.
/// Trả về `None` ngoài Windows hoặc nếu lời gọi native thất bại.
pub fn windows_version_string() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let (major, minor, build) = sys::windows_version()?;
        let name = match (major, build) {
            (10, 22000..) => "Windows 11",
            (10, _) => "Windows 10",
            _ => "Windows",
        };
        Some(format!("{name} ({major}.{minor}.{build})"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    #[test]
    fn windows_version_is_sane() {
        let s = super::windows_version_string().expect("native windows version");
        assert!(s.starts_with("Windows "), "unexpected: {s}");
        assert!(s.contains('('), "unexpected: {s}");
    }
}
