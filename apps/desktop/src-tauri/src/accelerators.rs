//! Phím tắt trình duyệt bắt ở tầng WebView2 (`AcceleratorKeyPressed`).
//!
//! Vì sao cần thêm đường này khi đã có `SHORTCUT_FORWARD_JS`: script trong trang
//! bắt `keydown` rồi điều hướng tới host giả để Rust chuyển cho toolbar, nhưng
//! có hai chỗ JavaScript không vá được:
//!  - focus đang ở ô nhập liệu — `editable()` cố ý bỏ qua `Ctrl+L`, chữ số, `Tab`
//!    để không cướp phím gõ chữ, nên phím tắt mất tác dụng đúng lúc người dùng
//!    đang gõ;
//!  - trang không chạy được script của ta (CSP của trang chặn, khung `sandbox`,
//!    hoặc tài liệu chưa kịp có listener).
//!
//! `AcceleratorKeyPressed` bắn TRƯỚC khi phím tới trang, trên luồng UI, nên chặn
//! được cả hai trường hợp. Tập phím ở đây cố ý TRÙNG đúng tập của
//! `SHORTCUT_FORWARD_JS`: hai đường không được chuyển hai tập khác nhau, nếu
//! không cùng một phím sẽ hành xử khác nhau tuỳ focus đang ở đâu.
//!
//! Payload giữ nguyên hình dạng của sự kiện `browser://key` để App.tsx phát lại
//! thành `keydown` và mọi nhánh xử lý sẵn có dùng chung một đường.

#![cfg(target_os = "windows")]

/// Điểm chặn mức WebView2 (COM) trên Windows.
pub mod webview2;

/// Một tổ hợp phím cần chuyển cho toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// Giá trị `KeyboardEvent.key` mà App.tsx sẽ thấy sau khi phát lại.
    pub key: &'static str,
    /// `KeyboardEvent.code`; rỗng khi không nhánh nào cần tới.
    pub code: &'static str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Shortcut {
    /// Hình dạng payload của `browser://key` (xem `browser::forward_shortcut`).
    pub fn payload(self) -> serde_json::Value {
        serde_json::json!({
            "key": self.key,
            "code": self.code,
            "ctrlKey": self.ctrl,
            "metaKey": false,
            "shiftKey": self.shift,
            "altKey": self.alt,
        })
    }
}

/// Mã phím ảo Windows (`VK_*`) của những phím không phải chữ cái.
const VK_TAB: u32 = 0x09;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_HOME: u32 = 0x24;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_F1: u32 = 0x70;
const VK_F5: u32 = 0x74;
const VK_F6: u32 = 0x75;
const VK_F11: u32 = 0x7A;
const VK_OEM_PLUS: u32 = 0xBB;
const VK_OEM_MINUS: u32 = 0xBD;
const VK_OEM_2: u32 = 0xBF;

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// `Ctrl` + chữ cái: đúng bằng `PLAIN_LETTERS` của `SHORTCUT_FORWARD_JS`.
const CTRL_LETTERS: [(u32, &str, &str); 9] = [
    (0x54, "t", "T"),
    (0x57, "w", "W"),
    (0x4C, "l", "L"),
    (0x44, "d", "D"),
    (0x4A, "j", "J"),
    (0x48, "h", "H"),
    (0x4B, "k", "K"),
    (0x52, "r", "R"),
    (0x51, "q", "Q"),
];

/// `Ctrl+Shift` + chữ cái: đúng bằng `SHIFT_LETTERS` của `SHORTCUT_FORWARD_JS`.
const CTRL_SHIFT_LETTERS: [(u32, &str, &str); 5] = [
    (0x4E, "n", "N"),
    (0x4F, "o", "O"),
    (0x46, "f", "F"),
    (0x52, "r", "R"),
    (0x54, "t", "T"),
];

/// Tổ hợp phím cần chuyển cho toolbar, `None` là để trang/WebView2 xử lý như cũ.
///
/// `ctrl`/`shift`/`alt` là trạng thái phím bổ trợ lúc bấm, đọc bằng `GetKeyState`
/// vì `AcceleratorKeyPressed` không mang theo trạng thái của `Ctrl` và `Shift`.
pub fn shortcut_for(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<Shortcut> {
    // F1 (bảng phím tắt), F5 (tải lại), F6 (ô địa chỉ), F11 (toàn màn hình):
    // nhận cả khi không giữ Ctrl, giống `FKEYS` bên JS.
    if !alt {
        let fkey = match vk {
            VK_F1 => "F1",
            VK_F5 => "F5",
            VK_F6 => "F6",
            VK_F11 => "F11",
            _ => return ctrl_shortcut(vk, ctrl, shift),
        };
        return Some(Shortcut {
            key: fkey,
            code: "",
            ctrl,
            shift,
            alt: false,
        });
    }
    // AltGr là Ctrl+Alt trên bàn phím quốc tế: không được cắt phím gõ chữ.
    if ctrl {
        return None;
    }
    let key = match vk {
        VK_LEFT => "ArrowLeft",
        VK_RIGHT => "ArrowRight",
        VK_HOME => "Home",
        _ => return None,
    };
    Some(Shortcut {
        key,
        code: "",
        ctrl: false,
        shift,
        alt: true,
    })
}

/// Nhánh `Ctrl` / `Ctrl+Shift`: chỉ những tổ hợp đã có trong
/// `SHORTCUT_FORWARD_JS`, để bật đường COM không làm xuất hiện phím tắt mới.
fn ctrl_shortcut(vk: u32, ctrl: bool, shift: bool) -> Option<Shortcut> {
    if !ctrl {
        return None;
    }
    if let Some(key) = letter_key(vk, shift) {
        return Some(Shortcut {
            key,
            code: "",
            ctrl: true,
            shift,
            alt: false,
        });
    }
    if let Some(key) = symbol_key(vk, shift) {
        return Some(Shortcut {
            key,
            code: "",
            ctrl: true,
            shift,
            alt: false,
        });
    }
    let key = match vk {
        VK_TAB => "Tab",
        VK_PRIOR => "PageUp",
        VK_NEXT => "PageDown",
        0x30..=0x39 => DIGITS[(vk - 0x30) as usize],
        _ => return None,
    };
    Some(Shortcut {
        key,
        code: "",
        ctrl: true,
        shift,
        alt: false,
    })
}

/// Tra bảng chữ cái, trả về `KeyboardEvent.key` đúng như trang sẽ thấy (chữ hoa
/// khi giữ Shift).
fn letter_key(vk: u32, shift: bool) -> Option<&'static str> {
    let table: &[(u32, &'static str, &'static str)] = if shift {
        &CTRL_SHIFT_LETTERS
    } else {
        &CTRL_LETTERS
    };
    let found = table.iter().find(|(code, _, _)| *code == vk);
    let (_, plain, shifted) = found?;
    Some(if shift { *shifted } else { *plain })
}

/// `=`, `-`, `/` và biến thể giữ Shift của chúng.
fn symbol_key(vk: u32, shift: bool) -> Option<&'static str> {
    let key = match (vk, shift) {
        (VK_OEM_PLUS, false) => "=",
        (VK_OEM_PLUS, true) => "+",
        (VK_OEM_MINUS, false) => "-",
        (VK_OEM_MINUS, true) => "_",
        (VK_OEM_2, false) => "/",
        (VK_OEM_2, true) => "?",
        _ => return None,
    };
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_letters_map_to_lowercase_keys() {
        for (vk, key) in [(0x54_u32, "t"), (0x57, "w"), (0x4C, "l"), (0x52, "r")] {
            let sc = shortcut_for(vk, true, false, false).expect("phải nhận tổ hợp");
            assert_eq!(sc.key, key);
            assert!(sc.ctrl && !sc.shift && !sc.alt);
        }
    }

    #[test]
    fn shift_letters_only_cover_the_forwarded_set() {
        assert_eq!(
            shortcut_for(0x54, true, true, false).map(|s| s.key),
            Some("T")
        );
        assert_eq!(
            shortcut_for(0x46, true, true, false).map(|s| s.key),
            Some("F")
        );
        // Ctrl+Shift+A không có trong SHORTCUT_FORWARD_JS.
        assert!(shortcut_for(0x41, true, true, false).is_none());
        // Ctrl+A (chọn tất cả) phải ở lại với trang.
        assert!(shortcut_for(0x41, true, false, false).is_none());
    }

    #[test]
    fn plain_keys_stay_with_the_page() {
        for vk in [0x54_u32, 0x57, 0x4C, 0x52, 0x31, VK_TAB] {
            assert!(shortcut_for(vk, false, false, false).is_none(), "vk {vk}");
        }
    }

    #[test]
    fn altgr_is_not_swallowed_and_alt_navigation_is() {
        // AltGr = Ctrl+Alt: phím gõ chữ của bàn phím quốc tế.
        assert!(shortcut_for(0x54, true, false, true).is_none());
        let left = shortcut_for(VK_LEFT, false, false, true).expect("Alt+←");
        assert_eq!(left.key, "ArrowLeft");
        assert!(left.alt && !left.ctrl);
        assert_eq!(
            "Home",
            shortcut_for(VK_HOME, false, false, true).unwrap().key
        );
    }

    #[test]
    fn f_keys_keep_ctrl_and_shift() {
        let sc = shortcut_for(VK_F5, true, true, false).expect("Ctrl+Shift+F5");
        assert!(sc.ctrl && sc.shift && !sc.alt);
        assert_eq!(sc.key, "F5");
        assert!(shortcut_for(VK_F5, false, false, false).is_some());
    }

    #[test]
    fn digits_tab_and_paging_are_forwarded() {
        assert_eq!(
            shortcut_for(0x31, true, false, false).map(|s| s.key),
            Some("1")
        );
        assert_eq!(
            shortcut_for(VK_TAB, true, true, false).map(|s| s.key),
            Some("Tab")
        );
        let up = shortcut_for(VK_PRIOR, true, false, false).expect("Ctrl+PageUp");
        assert_eq!(up.key, "PageUp");
        assert_eq!(
            "PageDown",
            shortcut_for(VK_NEXT, true, false, false).unwrap().key
        );
    }

    #[test]
    fn payload_has_the_shape_app_tsx_reads() {
        let p = shortcut_for(0x54, true, false, false).map(Shortcut::payload);
        let p = p.expect("Ctrl+T");
        assert_eq!(p["key"], "t");
        assert_eq!(p["code"], "");
        assert_eq!(p["ctrlKey"], true);
        assert_eq!(p["metaKey"], false);
        assert_eq!(p["shiftKey"], false);
        assert_eq!(p["altKey"], false);
    }
}
