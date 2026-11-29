//! Áp bộ lọc thẩm mỹ vào webview thật (Windows/WebView2).
//!
//! Luồng một lượt tải trang:
//! 1. `NavigationCompleted` bắn trên luồng UI -> hỏi trang "cho tao biết class và
//!    id đang có" bằng `ExecuteScript`. JS chạy trong trang CHỈ trả về hai danh
//!    sách chuỗi; không bridge IPC, không API của ứng dụng (ADR-002 giữ nguyên).
//! 2. Trả lời về -> tra engine ở luồng nền (hàng nghìn selector không được giữ
//!    luồng UI) -> nhảy lại luồng UI chèn `<style>` bằng `ExecuteScript`.
//! 3. SPA đổi nội dung không điều hướng: CSS nằm trong `<style id>` nên mỗi lần
//!    áp dụng chỉ là ghi đè textContent, và ta nạp lại sau mọi navigation.
//!
//! Scriptlet `##+js(...)` đi cùng lượt đó: engine trả sẵn JS trong `injected_script`,
//! ta chèn ngay sau CSS (xem `page_script`). Hệ quả: scriptlet chạy SAU khi trang
//! tải xong, đủ cho các hook dùng về sau (`prevent-fetch`, `json-prune`,
//! `no-setTimeout-if`, `window.open-defuser`…) nhưng không kịp cho những gì trang
//! đã đọc trước đó (`set-constant`, `abort-on-property-read`).
//!
//! Vì sao không dùng `AddScriptToExecuteOnDocumentCreated` cho scriptlet: hook đó
//! sống vĩnh viễn theo webview và không cho đổi nội dung theo từng trang, còn
//! đăng ký lại mỗi navigation thì phải gỡ đăng ký cũ (bất đồng bộ, dễ chồng script
//! của trang trước lên trang sau) — chưa kiểm chứng được thì chưa làm. Xem ROADMAP.

#![cfg(target_os = "windows")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2NavigationCompletedEventArgs,
    ICoreWebView2NavigationCompletedEventHandler, ICoreWebView2_2,
};
use webview2_com::{EventClosure, ExecuteScriptCompletedHandler, NavigationCompletedEventHandler};
use windows::core::{Interface, BOOL, HSTRING};

use crate::filters::BlockerHandle;

/// Số class/id tối đa nhận từ một trang. Vượt thì luật chung bỏ sót phần sau —
/// thà ẩn thiếu còn hơn kéo chậm trang có hàng nghìn phần tử.
const MAX_TOKENS: usize = 4000;

/// Chạy trong trang. Kết quả là JSON `[["class..."],["id..."]]`; đó là toàn bộ
/// dữ liệu từ web đi ngược về phía ứng dụng.
const COLLECT_SCRIPT: &str = concat!(
    "(() => {",
    "const MAX = ",
    stringify!(MAX_TOKENS),
    ";",
    "const pick = (sel, prop) => {",
    "const out = []; const seen = new Set();",
    "for (const el of document.querySelectorAll(sel)) {",
    "const v = el[prop]; if (typeof v !== 'string' || !v) continue;",
    "for (const part of v.split(/\\s+/)) {",
    "if (!part || seen.has(part)) continue;",
    "seen.add(part); out.push(part);",
    "if (out.length >= MAX) return out;",
    "}}}",
    "return out;};",
    "return JSON.stringify([pick('[class]','className'), pick('[id]','id')]);",
    "})()"
);

/// Trả trang về trạng thái trước khi bị ẩn: xoá CSS và bỏ ẩn động. Thiếu bước này
/// thì tắt chặn, tắt theo trang hay tắt một danh sách vẫn để trang bị ẩn phần tử.
const RESET_SCRIPT: &str = concat!(
    "(() => {",
    "const el = document.getElementById('__bytwina_cosmetic__');",
    "if (el) el.textContent = '';",
    "document.querySelectorAll('[data-bytwina-hidden]').forEach((n) => {",
    "n.removeAttribute('data-bytwina-hidden');",
    "n.style.removeProperty('display');",
    "});",
    "})()"
);

/// CSS nhúng dưới dạng chuỗi JS an toàn (JSON-escape), ghi đè `<style>` cũ.
fn apply_script(css: &str, dynamic: bool) -> String {
    let literal = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(() => {{\
const ID = \"__bytwina_cosmetic__\";\
let el = document.getElementById(ID);\
if (!el) {{\
el = document.createElement('style');\
el.id = ID;\
el.type = 'text/css';\
(document.head || document.documentElement).appendChild(el);\
}}\
el.textContent = {literal};\
if ({dynamic} && !window.__bytwina_dynamic_observer__) {{\
window.__bytwina_dynamic_observer__ = true;\
let timer = 0;\
const keyword = /(^|[-_])(ad|ads|advert|banner|sponsor|promoted)([-_]|$)/i;\
const scan = (nodes) => {{ let count = 0; nodes.forEach((node) => {{\
if (count >= 50 || !(node instanceof Element)) return;\
const text = ((typeof node.className === 'string') ? node.className : '') + ' ' + (node.id || '');\
if (!keyword.test(text)) return;\
const rect = node.getBoundingClientRect();\
if (rect.width < 80 || rect.height < 40 || rect.width > window.innerWidth * 1.2) return;\
node.setAttribute('data-bytwina-hidden', 'dynamic'); node.style.setProperty('display', 'none', 'important'); count++;\
}}); }};\
window.__bytwina_dynamic_observer_instance__ = new MutationObserver((records) => {{\
clearTimeout(timer); timer = setTimeout(() => {{ const nodes = []; records.forEach((r) => r.addedNodes.forEach((n) => nodes.push(n))); scan(nodes.slice(0, 50)); }}, 80);\
}});\
window.__bytwina_dynamic_observer_instance__.observe(document.documentElement || document.body, {{ childList: true, subtree: true }});\
}}\
if (!window.__bytwina_observer__) {{\
window.__bytwina_observer__ = new MutationObserver(() => {{\
if (!document.getElementById(ID) && (document.head || document.documentElement)) {{\
let re = document.createElement('style');\
re.id = ID;\
re.type = 'text/css';\
re.textContent = {literal};\
(document.head || document.documentElement).appendChild(re);\
}}\
}});\
window.__bytwina_observer__.observe(document.documentElement || document.body, {{ childList: true, subtree: true }});\
}}\
}})()"
    )
}

thread_local! {
    static REGISTRATIONS: RefCell<
        HashMap<String, (ICoreWebView2NavigationCompletedEventHandler, i64)>,
    > = RefCell::new(HashMap::new());
}

/// Nhãn các webview đang gắn bộ lọc. Chỉ có chuỗi nên chia sẻ được giữa các luồng;
/// REGISTRATIONS giữ giao diện COM nên phải nằm lại thread-local của luồng UI.
static ATTACHED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn remember_attached(label: &str) {
    let mut labels = match ATTACHED.lock() {
        Ok(l) => l,
        Err(e) => e.into_inner(),
    };
    if !labels.iter().any(|l| l == label) {
        labels.push(label.to_string());
    }
}

fn forget_attached(label: &str) {
    let mut labels = match ATTACHED.lock() {
        Ok(l) => l,
        Err(e) => e.into_inner(),
    };
    labels.retain(|l| l != label);
}

pub fn attach(webview: &Webview<tauri::Wry>, app: AppHandle, handle: BlockerHandle) {
    let label = webview.label().to_string();
    let _ = webview.with_webview(move |pv| {
        let label_cloned = label.clone();
        let Ok(core) = (unsafe { pv.controller().CoreWebView2() }) else {
            log::error!("[{label}] không lấy được ICoreWebView2 cho lọc thẩm mỹ");
            return;
        };
        let Ok(core2) = core.cast::<ICoreWebView2_2>() else {
            log::error!("[{label}] ICoreWebView2_2 không khả dụng, bỏ lọc thẩm mỹ");
            return;
        };
        // Tab ngủ rồi mở lại / attach lặp: một navigation chỉ tính một lần.
        if let Some((_, old_token)) = REGISTRATIONS.with(|r| r.borrow_mut().remove(&label)) {
            let _ = unsafe { core2.remove_NavigationCompleted(old_token) };
        }

        let closure: EventClosure<
            Option<ICoreWebView2>,
            Option<ICoreWebView2NavigationCompletedEventArgs>,
        > = Box::new(move |_sender, args| {
            // Chỉ tính khi điều hướng thành công; trang lỗi thì không có gì để ẩn.
            // Handler là FnMut nên `label` phải clone ra ngoài: closure giữ bản
            // clone, dòng đăng ký bên dưới vẫn dùng được bản gốc.
            let mut ok = BOOL::default();
            if let Some(args) = args.as_ref() {
                let _ = unsafe { args.IsSuccess(&mut ok) };
            }
            if ok.as_bool() {
                collect_and_apply(&app, &label_cloned, &handle);
            }
            Ok(())
        });

        let handler = NavigationCompletedEventHandler::create(closure);
        let mut token: i64 = 0;
        match unsafe { core2.add_NavigationCompleted(&handler, &mut token) } {
            Ok(()) => {
                REGISTRATIONS.with(|r| {
                    r.borrow_mut().insert(label.clone(), (handler, token));
                });
                remember_attached(&label);
            }
            Err(e) => log::error!("[{label}] đăng ký NavigationCompleted thất bại: {e}"),
        }
    });
}

pub fn detach(webview: &Webview<tauri::Wry>) {
    let label = webview.label().to_string();
    forget_attached(&label);
    let _ = webview.with_webview(move |pv| {
        let Some((_, token)) = REGISTRATIONS.with(|r| r.borrow_mut().remove(&label)) else {
            return;
        };
        if let Ok(core2) =
            unsafe { pv.controller().CoreWebView2() }.and_then(|c| c.cast::<ICoreWebView2_2>())
        {
            let _ = unsafe { core2.remove_NavigationCompleted(token) };
        }
    });
}

fn collect_and_apply(app: &AppHandle, label: &str, handle: &BlockerHandle) {
    let Some(webview) = app.get_webview(label) else {
        return;
    };
    let app_bg = app.clone();
    let label_bg = label.to_string();
    let blocker = handle.clone();
    let _ = webview.with_webview(move |pv| {
        let Ok(core) = (unsafe { pv.controller().CoreWebView2() }) else {
            return;
        };
        let step = ExecuteScriptCompletedHandler::create(Box::new(
            move |status: windows::core::Result<()>, json: String| {
                let json = if status.is_ok() { json } else { String::new() };
                let (classes, ids) = parse_lists(&json);
                // Giới hạn của COLLECT_SCRIPT: trang nhiều phần tử hơn MAX_TOKENS
                // thì danh sách trả về bị cắt, và ta không biết đã cắt ở đâu.
                if classes.len() >= MAX_TOKENS || ids.len() >= MAX_TOKENS {
                    log::debug!(
                        "[{label_bg}] trang vượt quá {MAX_TOKENS} class/id, bỏ sót phần sau"
                    );
                }
                let blocker = blocker.clone();
                let app_bg = app_bg.clone();
                let label_bg = label_bg.clone();
                // Tra engine + ghép CSS: hàng nghìn selector không được giữ luồng UI.
                drop(tauri::async_runtime::spawn_blocking(move || {
                    // Tắt chặn (toàn cục hoặc theo trang) phải trả lại những gì
                    // lượt tải trước đã ẩn, không chỉ ngừng ẩn thêm.
                    if !blocker.0.enabled() {
                        inject(&app_bg, &label_bg, "", "", false);
                        return;
                    }
                    let url = page_url(&app_bg, &label_bg);
                    // about:blank chỉ là chỗ trống lúc tạo tab lười.
                    if url.is_empty() || url == crate::navigation::NEW_TAB_URL {
                        return;
                    }
                    if blocker.0.is_url_site_disabled(&url) {
                        inject(&app_bg, &label_bg, "", "", false);
                        return;
                    }
                    let Some(engine) = blocker.0.snapshot_engine() else {
                        return;
                    };
                    let dynamic = crate::cosmetic::is_high_risk(&url);
                    let fill = crate::cosmetic::apply(&engine, &url, &classes, &ids);
                    log::debug!(
                        "[{label_bg}] ẩn {} quy tắc thẩm mỹ, scriptlet dài {} ký tự",
                        crate::cosmetic::count(&fill.css),
                        fill.scriptlets.len()
                    );
                    inject(&app_bg, &label_bg, &fill.css, &fill.scriptlets, dynamic);
                }));
                Ok(())
            },
        ));
        // create() đã trả về giao diện COM; không cần ghi kiểu tường minh.
        let _ = unsafe { core.ExecuteScript(&HSTRING::from(COLLECT_SCRIPT), &step) };
    });
}

/// Ghép một lần chèn cho trang: CSS (hoặc lệnh xoá CSS cũ) rồi tới scriptlet.
/// Tách khỏi `inject` để test được mà không cần WebView2.
fn page_script(css: &str, scriptlets: &str, dynamic: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    // Rỗng nghĩa là không còn gì để ẩn: xoá CSS cũ thay vì ghi đè bằng chuỗi rỗng,
    // để trang không giữ lại phần tử đã bị ẩn động.
    if css.is_empty() {
        parts.push(RESET_SCRIPT.to_string());
    } else {
        parts.push(apply_script(css, dynamic));
    }
    if !scriptlets.is_empty() {
        parts.push(crate::cosmetic::scriptlets::wrap(scriptlets));
    }
    parts.join("\n")
}

/// Chèn CSS + scriptlet. Phải quay về luồng UI vì script chạy trên webview.
/// Dùng `Webview::eval` của Tauri (nó gọi đúng ExecuteScript bên trong) thay vì
/// tự dựng completed handler: cùng việc, ít chỗ sai hơn nhiều.
fn inject(app: &AppHandle, label: &str, css: &str, scriptlets: &str, dynamic: bool) {
    let Some(webview) = app.get_webview(label) else {
        return;
    };
    if let Err(e) = webview.eval(page_script(css, scriptlets, dynamic)) {
        log::debug!("[{label}] chèn bộ lọc thẩm mỹ thất bại: {e}");
    }
}

/// Áp lại bộ lọc cho mọi tab đang mở: đổi danh sách, sửa luật riêng hay bật/tắt
/// chặn phải thấy ngay, không bắt người dùng tải lại trang.
pub fn refresh_all(app: &AppHandle) {
    let labels = match ATTACHED.lock() {
        Ok(l) => l.clone(),
        Err(e) => e.into_inner().clone(),
    };
    if labels.is_empty() {
        return;
    }
    // Lệnh IPC chạy ở luồng khác; ExecuteScript phải chạy trên luồng UI.
    let app_bg = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(handle) = app_bg.try_state::<BlockerHandle>() else {
            return;
        };
        for label in labels {
            collect_and_apply(&app_bg, &label, &handle);
        }
    });
}

/// `[["a","b"],["c"]]` -> (classes, ids). JSON hỏng hoặc sai hình dạng: coi như
/// trang không đóng góp gì — không tin dữ liệu đến từ web.
fn parse_lists(json: &str) -> (Vec<String>, Vec<String>) {
    let Ok(parsed) = serde_json::from_str::<[Vec<String>; 2]>(json) else {
        return (Vec::new(), Vec::new());
    };
    (parsed[0].clone(), parsed[1].clone())
}

fn page_url(app: &AppHandle, label: &str) -> String {
    app.get_webview(label)
        .and_then(|w| w.url().ok())
        .map(|u| u.to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_script_escapes_css_as_a_json_string() {
        let script = apply_script(".a{content:\"]\"}", false);
        assert!(script.contains("__bytwina_cosmetic__"), "{script}");
        assert!(script.contains(r#"\""#), "phải escape dấu nháy: {script}");
        assert!(
            !script.contains("tauri"),
            "không được lộ API ứng dụng: {script}"
        );
    }

    #[test]
    fn page_script_keeps_css_and_scriptlets_together() {
        // Không có gì để ẩn và không có scriptlet: vẫn phải trả trang về trạng thái cũ.
        assert_eq!(page_script("", "", false), RESET_SCRIPT);
        let both = page_script(".promo{display:none!important;}", "try {} catch (e) {}", true);
        assert!(both.contains("__bytwina_cosmetic__"), "{both}");
        assert!(both.contains("__bytwina_scriptlets__"), "{both}");
        // Chỉ có scriptlet (trang không có selector nào): CSS vẫn được reset trước.
        let only_scriptlet = page_script("", "try {} catch (e) {}", false);
        assert!(only_scriptlet.starts_with(RESET_SCRIPT), "{only_scriptlet}");
        assert!(only_scriptlet.contains("__bytwina_scriptlets__"), "{only_scriptlet}");
    }

    #[test]
    fn reset_script_only_touches_the_dom() {
        assert!(RESET_SCRIPT.contains("__bytwina_cosmetic__"));
        assert!(RESET_SCRIPT.contains("data-bytwina-hidden"));
        for forbidden in ["fetch", "XMLHttpRequest", "window.cr", "postMessage"] {
            assert!(
                !RESET_SCRIPT.contains(forbidden),
                "script reset không được chứa {forbidden}"
            );
        }
    }

    #[test]
    fn collect_script_only_touches_the_dom() {
        assert!(COLLECT_SCRIPT.contains("querySelectorAll"));
        for forbidden in ["fetch", "XMLHttpRequest", "window.cr", "postMessage"] {
            assert!(
                !COLLECT_SCRIPT.contains(forbidden),
                "script đọc trang không được chứa {forbidden}"
            );
        }
    }

    #[test]
    fn malformed_or_unexpected_json_yields_nothing() {
        let (c, i) = parse_lists(r#"[["ad","sp"],["banner"]]"#);
        assert_eq!(c, vec!["ad".to_string(), "sp".to_string()]);
        assert_eq!(i, vec!["banner".to_string()]);
        assert_eq!(parse_lists(""), (Vec::new(), Vec::new()));
        assert_eq!(parse_lists("null"), (Vec::new(), Vec::new()));
        assert_eq!(parse_lists(r#"[["x"]]"#), (Vec::new(), Vec::new()));
        assert_eq!(parse_lists(r#"{"a":1}"#), (Vec::new(), Vec::new()));
    }
}
