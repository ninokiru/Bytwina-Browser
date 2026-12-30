//! Scriptlet `##+js(...)`: JS chèn vào trang để chặn hành vi quảng cáo.
//!
//! Crate `adblock` đổi `+js(tên, tham-số)` thành một lời gọi hàm và gom các lời
//! gọi vào `UrlSpecificResources::injected_script`, nhưng KHÔNG mang sẵn định
//! nghĩa hàm. Bộ resource chính thức của uBlock Origin là tệp riêng (GPL-3, phải
//! chuyển đổi bằng JS) nên ở đây chỉ có bộ viết tay trong `scriptlets/`: đúng tên
//! và đúng thứ tự tham số để luật trong EasyList/ABPVN gọi được.
//!
//! Luật gọi scriptlet không có trong danh sách dưới đây bị bỏ qua im lặng, giống
//! hệt trước đây với mọi luật `+js`. Thêm scriptlet mới = thêm tệp .js bắt đầu
//! bằng `function `, thêm một dòng vào `SOURCES`, rồi thêm test.
//!
//! Giới hạn hiện tại: chèn ở `NavigationCompleted` (cùng lượt với CSS), không
//! phải document-start, nên scriptlet chỉ chặn được hành vi xảy ra SAU khi trang
//! tải xong. Xem docs/ROADMAP.md.

use adblock::resources::{Resource, ResourceType};
use base64::Engine as _;

/// (tên, tên khác, nội dung JS). Tên viết thiếu `.js` vẫn khớp vì crate tự thêm
/// đuôi khi tra; `aliases` để khớp tên viết tắt mà uBO và các danh sách hay dùng.
const SOURCES: &[(&str, &[&str], &str)] = &[
    (
        "set-constant.js",
        &["set.js"],
        include_str!("set-constant.js"),
    ),
    (
        "abort-on-property-read.js",
        &["aopr.js"],
        include_str!("abort-on-property-read.js"),
    ),
    (
        "no-web-rtc.js",
        &["nowebrtc.js"],
        include_str!("no-web-rtc.js"),
    ),
    (
        "window.open-defuser.js",
        &["popup.js"],
        include_str!("window.open-defuser.js"),
    ),
    (
        "prevent-fetch.js",
        &["no-fetch-if.js"],
        include_str!("prevent-fetch.js"),
    ),
    ("json-prune.js", &[], include_str!("json-prune.js")),
    (
        "no-setTimeout-if.js",
        &["no-settimeout-if.js"],
        include_str!("no-set-timeout-if.js"),
    ),
    (
        "no-setInterval-if.js",
        &["no-setinterval-if.js"],
        include_str!("no-set-interval-if.js"),
    ),
];

/// Resource gắn vào engine: đủ cho `##+js(...)` của các luật phổ biến. Dữ liệu
/// nằm trong binary, không đọc đĩa và không tải mạng.
pub fn resources() -> Vec<Resource> {
    SOURCES
        .iter()
        .map(|(name, aliases, body)| Resource {
            name: (*name).to_string(),
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            kind: ResourceType::Template,
            content: base64::engine::general_purpose::STANDARD.encode(body),
            dependencies: Vec::new(),
            permission: Default::default(),
        })
        .collect()
}

/// Mã nhận diện nội dung, để một bộ scriptlet không chạy hai lần trên cùng một
/// trang: bộ lọc được áp lại sau mỗi lần đổi danh sách hoặc đổi công tắc.
/// FNV-1a 64 bit: không cần chất lượng mật mã, chỉ cần ổn định.
fn fingerprint(scriptlets: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in scriptlets.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Bọc phần JS mà crate sinh ra vào một IIFE có mã chống chạy lặp. Không sửa gì
/// bên trong: crate đã bọc từng lời gọi trong `try/catch` và đã escape tham số do
/// danh sách đưa vào, sửa tay chỉ làm hỏng thứ đã đúng.
pub fn wrap(scriptlets: &str) -> String {
    format!(
        "(() => {{\
if (window.__bytwina_scriptlets__ === {id}) {{ return; }}\
window.__bytwina_scriptlets__ = {id};\
{scriptlets}\
}})()",
        id = fingerprint(scriptlets),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_source_is_a_function_style_template() {
        assert!(SOURCES.len() >= 6);
        for (name, _, body) in SOURCES {
            assert!(name.ends_with(".js"), "{name}");
            assert!(
                body.starts_with("function "),
                "{name} phải bắt đầu bằng function (crate mới nhận dạng được): {body}"
            );
        }
    }

    #[test]
    fn names_and_aliases_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (name, aliases, _) in SOURCES {
            assert!(seen.insert(*name), "trùng tên {name}");
            for alias in aliases.iter() {
                assert!(!alias.is_empty(), "alias rỗng trong {name}");
                assert!(seen.insert(*alias), "trùng tên hoặc alias {alias}");
            }
        }
    }

    /// Scriptlet chạy trong trang nên tuyệt đối không được với tới API ứng dụng.
    #[test]
    fn scriptlet_sources_never_touch_application_apis() {
        for (name, _, body) in SOURCES {
            for forbidden in ["tauri", "postMessage", "__TAURI", "window.chrome"] {
                assert!(
                    !body.contains(forbidden),
                    "{name} không được chứa {forbidden}"
                );
            }
        }
    }

    #[test]
    fn resources_are_base64_templates_with_known_names() {
        let list = resources();
        assert_eq!(list.len(), SOURCES.len());
        for wanted in [
            "set-constant.js",
            "abort-on-property-read.js",
            "no-web-rtc.js",
            "window.open-defuser.js",
            "prevent-fetch.js",
            "json-prune.js",
            "no-setTimeout-if.js",
            "no-setInterval-if.js",
        ] {
            assert!(
                list.iter().any(|resource| resource.name == wanted),
                "thiếu {wanted}"
            );
        }
        for resource in &list {
            assert!(matches!(&resource.kind, ResourceType::Template));
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(&resource.content)
                .expect("nội dung phải là base64");
            let text = String::from_utf8(decoded).expect("nội dung phải là UTF-8");
            assert!(text.starts_with("function "), "{}", resource.name);
        }
    }

    #[test]
    fn wrap_runs_once_per_page() {
        let body = "try { bytwina_set_constant('a'); } catch (e) {}";
        let script = wrap(body);
        assert!(script.starts_with("(() => {"));
        assert!(script.ends_with("})()"));
        assert!(script.contains("__bytwina_scriptlets__"));
        assert!(script.contains("bytwina_set_constant"));
        // Mã nhận diện xuất hiện đúng hai lần: một lần so sánh, một lần ghi lại.
        let id = fingerprint(body).to_string();
        assert_eq!(script.matches(&id).count(), 2);
        assert_ne!(fingerprint("x"), fingerprint("y"));
    }
}
