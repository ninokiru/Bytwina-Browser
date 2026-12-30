use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};
// Cho `app.autolaunch()` (bật/tắt khởi động cùng Windows) — gọi phía Rust nên
// không cần mục quyền trong capabilities, vốn chỉ gate lời gọi từ JS.
use tauri_plugin_autostart::ManagerExt as _;

use crate::browser::{self, BrowserState};
use crate::extensions;
use crate::fingerprint::FingerprintState;
use crate::navigation::{self, PopupQueue, NEW_TAB_URL};
use crate::terms;
/// Các bảng danh sách mở bằng webview nổi riêng (xem browser::show_panel).
/// `settings` và `menu` không có ở đây: chúng vẽ trong webview toolbar.
const PANEL_KINDS: [&str; 10] = [
    "bookmarks",
    "history",
    "downloads",
    "reading",
    "tabs",
    "dictionary",
    "notes",
    "sessions",
    "extensions",
    "scratch",
];

/// Lệnh IPC duy nhất toolbar được gọi. Tham số đầu luôn là action string;
/// mọi lệnh async để tránh deadlock WebView2 trên Windows (ADR-001).
#[tauri::command]
pub async fn browser_command(
    app: AppHandle,
    webview: tauri::Webview<tauri::Wry>,
    state: State<'_, BrowserState>,
    queue: State<'_, PopupQueue>,
    action: String,
    args: Option<Value>,
) -> Result<Value, String> {
    // ACL của Tauri CHẶN BỎ lệnh tùy biến khi origin gọi là cục bộ và dự án không
    // sinh app manifest (build.rs gọi tauri_build::build() trần). Vì vậy khả năng
    // duy nhất đáng tin là nhãn webview gọi tới: chỉ các webview nạp giao diện
    // cục bộ (toolbar, và webview bảng nổi tạo riêng — xem browser::show_panel).
    if webview.label() != "toolbar" && webview.label() != "panel" {
        return Err("lệnh này chỉ thanh công cụ được gọi".into());
    }
    let arg = |key: &str| -> Result<String, String> {
        args.as_ref()
            .and_then(|a| a.get(key))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("thiếu tham số '{key}' cho {action}"))
    };
    let normalized_action = match action.as_str() {
        "ext_update" => "ext_install",
        "ext_delete" => "ext_remove",
        other => other,
    };
    match normalized_action {
        "state" => Ok(serde_json::to_value(state.snapshot()).unwrap()),
        "new_tab" => {
            if !terms::is_accepted(&app) {
                return Err("cần chấp nhận điều khoản trước".into());
            }
            let url = args
                .as_ref()
                .and_then(|a| a.get("url"))
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| NEW_TAB_URL.to_string());
            let id = state.add_tab(url);
            // Tab mới phải được kích hoạt ngay — trước đây tạo xong nhưng vẫn
            // đứng ở tab cũ nên bấm ＋/Ctrl+T không thấy gì xảy ra.
            state.activate(id)?;
            // Mở tab là rời bảng nổi: đóng bảng để nó không treo lại trên trang mới.
            browser::hide_panel(&app);
            browser::focus_tab(&app, &state, id);
            browser::emit_state(&app, &state);
            Ok(serde_json::json!({ "tabId": id }))
        }
        "close_tab" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            // Đóng webview từ luồng async (không phải main thread) để tránh deadlock.
            browser::close_webview(&app, id);
            state.close_tab(id)?;
            match state.active_id() {
                Some(active) => browser::focus_tab(&app, &state, active),
                // Đóng tab cuối cùng: mở tab trống để trình duyệt luôn dùng được.
                None => {
                    let new_id = state.add_tab(NEW_TAB_URL.to_string());
                    state.activate(new_id)?;
                    browser::focus_tab(&app, &state, new_id);
                }
            }
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "activate_tab" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            state.activate(id)?;
            browser::hide_panel(&app);
            browser::focus_tab(&app, &state, id);
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        // Mở lại tab vừa đóng (Ctrl+Shift+T). Ở Rust để danh sách nhớ không mất
        // khi toolbar nạp lại, và giữ được tiêu đề cũ chứ không chỉ URL.
        "reopen_tab" => {
            let closed = state.take_closed().ok_or("không có tab nào để mở lại")?;
            let id = state.add_restored_tab(closed.url, closed.title, false, None);
            state.activate(id)?;
            browser::hide_panel(&app);
            browser::focus_tab(&app, &state, id);
            browser::emit_state(&app, &state);
            Ok(serde_json::json!({ "tabId": id }))
        }
        // Trang nội bộ mở thành tab thật (bytwina://settings): tab không có webview
        // nội dung, toolbar vẽ trang phủ cửa sổ. Mở trùng thì chuyển tới tab cũ.
        // Hiện chỉ Cài đặt là trang nội bộ dạng tab; các trang khác vẫn là bảng nổi.
        "open_internal" => {
            let page = arg("page")?;
            if page != "settings" {
                return Err(format!("trang nội bộ này không mở được dạng tab: {page}"));
            }
            let url = format!("bytwina://{page}");
            let id = match state.find_by_url(&url) {
                Some(id) => id,
                None => state.add_restored_tab(url, "Cài đặt".to_string(), false, None),
            };
            state.activate(id)?;
            // Trang Cài đặt phủ toàn cửa sổ nên bảng nổi phải đóng trước.
            browser::hide_panel(&app);
            browser::focus_tab(&app, &state, id);
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "navigate" => {
            if !terms::is_accepted(&app) {
                return Err("cần chấp nhận điều khoản trước".into());
            }
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            let input = arg("input")?;
            // bytwina://... là trang nội bộ: báo toolbar mở bảng, webview của tab
            // không được đụng tới (nạp nó sẽ chỉ ra trang lỗi hoặc trang tìm kiếm).
            match navigation::internal_page(&input) {
                Some(navigation::Internal::Known(page)) => {
                    let _ = app.emit_to("toolbar", "browser://page", page);
                    return Ok(Value::Null);
                }
                Some(navigation::Internal::Unknown) => {
                    return Err(format!("không có trang nội bộ nào tên: {input}"));
                }
                None => {}
            }
            let target = navigation::to_url_with(&input, search_prefix(&app));
            // Về thẻ mới: chỉ đổi trạng thái, KHÔNG điều hướng webview.
            // Gọi webview.navigate("about:blank") thì WebView2 vẫn bắn sự kiện tải
            // của trang cũ khoảng một giây sau, kéo URL về trang cũ và trang thẻ
            // mới vừa hiện lại biến mất — nút Home trông như không làm gì.
            if target == NEW_TAB_URL {
                state.go_blank(id);
                state.set_title(id, "Thẻ mới");
                browser::emit_state(&app, &state);
                return Ok(Value::Null);
            }
            browser::navigate_to(&app, &state, id, &target).await;
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "back" => {
            let id = state.active_id().ok_or("không có tab nào đang mở")?;
            if let Some(url) = state.back_target(id) {
                browser::navigate_to(&app, &state, id, &url).await;
                browser::emit_state(&app, &state);
            }
            Ok(Value::Null)
        }
        "forward" => {
            let id = state.active_id().ok_or("không có tab nào đang mở")?;
            if let Some(url) = state.forward_target(id) {
                browser::navigate_to(&app, &state, id, &url).await;
                browser::emit_state(&app, &state);
            }
            Ok(Value::Null)
        }
        "reload" => {
            browser::reload_active(&app, &state);
            Ok(Value::Null)
        }
        "stop" => {
            browser::stop_active(&app, &state);
            Ok(Value::Null)
        }
        // Tìm trong trang (Ctrl+F): tìm và tô màu, cuộn đến kết quả.
        "webview_find" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            let text = arg("text")?;
            let forward: bool = arg("forward")?.parse().unwrap_or(true);
            let case_sensitive: bool = arg("caseSensitive")?.parse().unwrap_or(false);
            let highlight_all: bool = arg("highlightAll")?.parse().unwrap_or(true);
            browser::webview_find(
                &app,
                &state,
                id,
                &text,
                forward,
                case_sensitive,
                highlight_all,
            )?;
            Ok(Value::Null)
        }
        "webview_find_count" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            let count = browser::webview_find_count(&app, &state, id)?;
            Ok(serde_json::json!({ "count": count }))
        }
        "webview_find_next" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            let forward: bool = arg("forward")?.parse().unwrap_or(true);
            browser::webview_find_next(&app, &state, id, forward)?;
            Ok(Value::Null)
        }
        "webview_find_clear" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            browser::webview_find_clear(&app, &state, id)?;
            Ok(Value::Null)
        }
        // In trang (Ctrl+P).
        "webview_print" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            browser::webview_print(&app, &state, id)?;
            Ok(Value::Null)
        }
        // Lưu trang dưới dạng HTML (Ctrl+S).
        "webview_save" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            browser::webview_save(&app, &state, id)?;
            Ok(Value::Null)
        }
        // Cửa sổ mới (Ctrl+N).
        "new_window" => {
            // Tạo tab mới trên cửa sổ hiện tại (cửa sổ hoàn toàn mới đòi hỏi Tauri WindowBuilder;
            // giữ lại stub để UI không bị treo, CI sẽ verify khi có MSVC).
            let _ = state.add_tab("about:blank".to_string());
            Ok(Value::Null)
        }
        // Mở DevTools cho tab (F12 / Ctrl+Shift+I).
        "webview_devtools" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            browser::webview_devtools(&app, &state, id)?;
            Ok(Value::Null)
        }
        // Mở Console cho tab (Ctrl+Shift+J).
        "webview_console" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            browser::webview_console(&app, &state, id)?;
            Ok(Value::Null)
        }
        // Xem mã nguồn trang (Ctrl+U).
        "webview_view_source" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            browser::webview_view_source(&app, &state, id)?;
            Ok(Value::Null)
        }
        // Chế độ đọc: fetch trang, trích xuất nội dung bài viết bằng dom_smoothie.
        "reader_extract" => {
            let url = arg("url")?;
            let response = ureq::get(&url)
                .call()
                .map_err(|e| format!("không tải được trang: {e}"))?;
            let mut body = response.into_body();
            let html = body
                .read_to_string()
                .map_err(|e| format!("không đọc được nội dung: {e}"))?;
            let mut readability = dom_smoothie::Readability::new(html, Some(url.as_str()), None)
                .map_err(|e| format!("không trích xuất nội dung: {e}"))?;
            let article = readability
                .parse()
                .map_err(|e| format!("không trích xuất nội dung: {e}"))?;
            Ok(serde_json::json!({
                "html": article.content.to_string(),
                "title": article.title,
            }))
        }
        "popup_allow" => Err("popup_allow đã bỏ: popup luôn mở thành tab nền".into()),
        "popup_drain" => {
            let urls = queue.drain();
            // Tab nền tạo lười: chưa nạp webview cho tới khi người dùng kích hoạt,
            // tránh tạo hàng loạt webview rỗng khi trang mở nhiều popup.
            for u in urls.iter() {
                state.add_tab(u.clone());
            }
            if !urls.is_empty() {
                browser::emit_state(&app, &state);
            }
            Ok(serde_json::json!({ "urls": urls }))
        }
        // ===== M2: bookmarks / history / settings / session =====
        "bookmark_add" => with_db(&app, |db| {
            db.add_bookmark(
                &arg("title")?,
                &arg("url")?,
                &arg("folder").unwrap_or_default(),
            )?;
            Ok(())
        }),
        "bookmark_remove" => with_db(&app, |db| {
            db.remove_bookmark(arg("id")?.parse().map_err(|_| "id không hợp lệ")?)
        }),
        "bookmark_list" => with_db(&app, |db| to_json(db.list_bookmarks()?)),
        "bookmark_export_html" => with_db(&app, |db| {
            let bookmarks = db.list_bookmarks()?;
            let mut html = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
            for b in bookmarks {
                html.push_str(&format!("    <DT><A HREF=\"{}\">{}</A>\n", b.url, b.title));
            }
            html.push_str("</DL><p>\n");
            Ok(Value::String(html))
        }),
        "bookmark_import_chrome" => {
            // Đọc tệp Bookmarks mặc định của Google Chrome trên Windows
            let mut count = 0usize;
            if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
                let chrome_bm_path = std::path::PathBuf::from(local_app_data)
                    .join("Google")
                    .join("Chrome")
                    .join("User Data")
                    .join("Default")
                    .join("Bookmarks");
                if chrome_bm_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&chrome_bm_path) {
                        if let Ok(json) = serde_json::from_str::<Value>(&content) {
                            if let Some(roots) = json.get("roots").and_then(|r| r.as_object()) {
                                fn extract_bm(node: &Value, list: &mut Vec<(String, String)>) {
                                    if let Some(children) =
                                        node.get("children").and_then(|c| c.as_array())
                                    {
                                        for child in children {
                                            extract_bm(child, list);
                                        }
                                    } else if let (Some(name), Some(url)) = (
                                        node.get("name").and_then(|n| n.as_str()),
                                        node.get("url").and_then(|u| u.as_str()),
                                    ) {
                                        if url.starts_with("http://") || url.starts_with("https://")
                                        {
                                            list.push((name.to_string(), url.to_string()));
                                        }
                                    }
                                }
                                let mut extracted = Vec::new();
                                for (_key, val) in roots {
                                    extract_bm(val, &mut extracted);
                                }
                                count = extracted.len();
                                with_db(&app, |db| {
                                    for (title, url) in extracted {
                                        let _ = db.add_bookmark(&title, &url, "Chrome");
                                    }
                                    Ok(())
                                })?;
                            }
                        }
                    }
                }
            }
            Ok(serde_json::json!({ "imported": count }))
        }
        "history_search" => with_db(&app, |db| {
            let q = args
                .as_ref()
                .and_then(|a| a.get("query"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            to_json(db.search_history(q, 200)?)
        }),
        "history_clear" => with_db(&app, |db| {
            db.clear_history()?;
            Ok(())
        }),
        "settings_set" => {
            let key = arg("key")?;
            let value = arg("value")?;
            if key == "extensionsPreview" {
                return Err("hãy dùng ext_preview_set để đổi chế độ preview tiện ích".into());
            }
            with_db(&app, |db| {
                db.set_setting(&key, &value)?;
                Ok(Value::Null)
            })
        }
        "settings_get" => with_db(&app, |db| db.get_setting(&arg("key")?)),
        "ext_preview_set" => {
            let enabled = matches!(arg("enabled")?.as_str(), "1" | "true");
            let db = db_handle(&app)?;
            db.set_setting("extensionsPreview", if enabled { "1" } else { "0" })?;
            reload_extensions(&app, &db);
            extensions::apply_to_tabs(&app, &state);
            Ok(Value::Bool(enabled))
        }
        "session_save" => {
            if state.is_private() {
                return Ok(Value::Null);
            }
            with_db(&app, |db| {
                let snap = state.snapshot();
                let active_index = snap
                    .active_tab
                    .and_then(|a| snap.tabs.iter().position(|t| t.id == a))
                    .map(|p| p as i64)
                    .unwrap_or(-1);
                let tabs = snap
                    .tabs
                    .iter()
                    .map(|t| crate::db::SessionTab {
                        url: t.url.clone(),
                        title: t.title.clone(),
                        pinned: t.pinned,
                        group: t.group.clone(),
                    })
                    .collect::<Vec<_>>();
                db.save_session(&tabs, active_index)?;
                Ok(())
            })
        }
        "session_load" => with_db(&app, |db| db.load_session()),
        "session_clear" => with_db(&app, |db| {
            db.clear_session()?;
            Ok(())
        }),
        // ===== Lưu và nạp phiên theo tên (Named Sessions) =====
        "session_save_named" => {
            let name = arg("name")?;
            let name = name.trim();
            if name.is_empty() {
                return Err("tên phiên không được để trống".into());
            }
            let snap = state.snapshot();
            let tabs = snap
                .tabs
                .iter()
                .map(|t| crate::db::SessionTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    pinned: t.pinned,
                    group: t.group.clone(),
                })
                .collect::<Vec<_>>();
            let json = serde_json::to_string(&tabs).map_err(|e| e.to_string())?;
            with_db(&app, move |db| db.save_named_session(name, &json))
        }
        "session_list_named" => with_db(&app, |db| {
            let list = db.list_named_sessions()?;
            let mapped = list
                .into_iter()
                .map(|(name, json, created_at)| {
                    let tabs: Vec<crate::db::SessionTab> =
                        serde_json::from_str(&json).unwrap_or_default();
                    serde_json::json!({
                        "name": name,
                        "tabCount": tabs.len(),
                        "createdAt": created_at,
                    })
                })
                .collect::<Vec<_>>();
            Ok(Value::Array(mapped))
        }),
        "session_restore_named" => {
            let name = arg("name")?;
            let tabs_json = with_db(&app, move |db| {
                let list = db.list_named_sessions()?;
                list.into_iter()
                    .find(|(n, _, _)| n == &name)
                    .map(|(_, j, _)| j)
                    .ok_or_else(|| "không tìm thấy phiên lưu".to_string())
            })?;
            let tabs_str = tabs_json
                .as_str()
                .ok_or_else(|| "dữ liệu không hợp lệ".to_string())?;
            let tabs: Vec<crate::db::SessionTab> =
                serde_json::from_str(tabs_str).map_err(|e| e.to_string())?;
            // Mở lại các tab trong phiên
            for t in tabs {
                let id = state.add_tab(t.url);
                if t.pinned {
                    let _ = state.set_pinned(id, true);
                }
                if let Some(g) = t.group {
                    let _ = state.set_group(id, Some(g));
                }
            }
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "session_delete_named" => {
            let name = arg("name")?;
            with_db(&app, move |db| db.delete_named_session(&name))
        }
        "fingerprint_status" => {
            let fp = app.state::<FingerprintState>();
            Ok(serde_json::json!({ "enabled": fp.is_enabled() }))
        }
        "fingerprint_toggle" => {
            let fp = app.state::<FingerprintState>();
            let next = fp.toggle();
            Ok(serde_json::json!({ "enabled": next }))
        }
        // ===== Ghi chú theo URL (URL-Attached Notes) =====
        "note_get" => {
            let url = arg("url")?;
            with_db(&app, move |db| db.get_note(&url))
        }
        "note_set" => {
            let url = arg("url")?;
            let content = arg("content").unwrap_or_default();
            with_db(&app, move |db| db.set_note(&url, &content))
        }
        "note_delete" => {
            let url = arg("url")?;
            with_db(&app, move |db| db.delete_note(&url))
        }
        // Markdown do người dùng viết: parse bằng pulldown-cmark rồi ammonia
        // khử HTML nguy hiểm trước khi đưa vào webview. Không render ở JS để
        // tránh hai bộ lọc lệch nhau.
        "note_render" => {
            let content = arg("content")?;
            let parser = pulldown_cmark::Parser::new_ext(&content, pulldown_cmark::Options::all());
            let mut html = String::new();
            pulldown_cmark::html::push_html(&mut html, parser);
            Ok(Value::String(ammonia::clean(&html)))
        }
        "note_export_markdown" => with_db(&app, |db| {
            let notes = db.list_notes()?;
            let mut out = String::from("# Ghi chú Bytwina\n\n");
            for (url, content, _updated_at) in notes {
                out.push_str(&format!("## {url}\n\n{content}\n\n---\n\n"));
            }
            Ok(Value::String(out))
        }),
        // ===== Xem tệp cục bộ (Ctrl+O) =====
        // Hộp thoại native chặn luồng nên đẩy sang luồng blocking của Tokio;
        // chỉ tệp vừa chọn trong phiên này mới đọc được (allowlist).
        "file_pick" => {
            let picker = app.clone();
            let task = tauri::async_runtime::spawn_blocking(move || crate::fileview::pick(&picker));
            let picked = task.await.map_err(|e| e.to_string())??;
            let Some(path) = picked else {
                return Ok(Value::Null);
            };
            let access = app.state::<crate::fileview::FileAccess>();
            let path = access.allow(&path)?;
            crate::fileview::read(&path)
        }
        "file_read" => {
            let path = arg("path")?;
            let access = app.state::<crate::fileview::FileAccess>();
            let path = access.check(std::path::Path::new(&path))?;
            crate::fileview::read(&path)
        }
        // Mở tệp/thư mục của một mục trong danh sách tải xuống. Đường dẫn lấy từ
        // CSDL chứ không nhận từ webview, nên không phải nới allowlist của
        // `file_open_external` (vốn chỉ mở tệp người dùng tự chọn trong hộp thoại).
        "downloads_open" => {
            let id = arg("id")?.parse::<i64>().map_err(|_| "id không hợp lệ")?;
            let folder = arg("folder")? == "1";
            let db = db_handle(&app)?;
            let path = db
                .list_downloads()?
                .into_iter()
                .find(|d| d.id == id)
                .map(|d| d.path)
                .filter(|p| !p.is_empty())
                .ok_or("mục tải xuống không còn trong danh sách")?;
            let target = std::path::Path::new(&path);
            let target = if folder {
                target.parent().unwrap_or(target).to_path_buf()
            } else {
                target.to_path_buf()
            };
            tauri_plugin_opener::open_path(target, None::<&str>).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "file_open_external" => {
            let path = arg("path")?;
            let access = app.state::<crate::fileview::FileAccess>();
            let path = access.check(std::path::Path::new(&path))?;
            tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "pdf_get_form_fields" => {
            let path = arg("path")?;
            let access = app.state::<crate::fileview::FileAccess>();
            let path = access.check(std::path::Path::new(&path))?;
            crate::fileview::pdf_get_form_fields(&path)
        }
        "pdf_fill_form" => {
            let path = arg("path")?;
            let fields_json = arg("fields")?;
            let access = app.state::<crate::fileview::FileAccess>();
            let path = access.check(std::path::Path::new(&path))?;
            crate::fileview::pdf_fill_form(&path, &fields_json)
        }
        // ===== Hệ tiện ích (v1) =====
        "ext_list" => with_db(&app, |db| {
            let rows = db.list_extensions()?;
            let mut out = Vec::new();
            for row in rows {
                let manifest = extensions::Manifest::from_json(&row.manifest_json).ok();
                let requested = manifest
                    .as_ref()
                    .map(|m| m.requested_capabilities())
                    .unwrap_or_default();
                let host_permissions = manifest
                    .as_ref()
                    .map(|m| m.host_permissions.clone())
                    .unwrap_or_default();
                let granted = db.list_extension_permissions(&row.id)?;
                let bytes = db.extension_storage_bytes(&row.id)?;
                out.push(serde_json::json!({
                    "id": row.id,
                    "name": row.name,
                    "version": row.version,
                    "description": row.description,
                    "author": row.author,
                    "active": row.active,
                    "installedAt": row.installed_at,
                    "updatedAt": row.updated_at,
                    "requested": requested,
                    "granted": granted,
                    "hostPermissions": host_permissions,
                    "storageBytes": bytes,
                }));
            }
            Ok(Value::Array(out))
        }),
        "ext_logs" => with_db(&app, |db| {
            let id = arg("id")?;
            let limit = args
                .as_ref()
                .and_then(|a| a.get("limit"))
                .and_then(|v| v.as_i64())
                .unwrap_or(100);
            let logs = db
                .extension_logs(&id, limit)?
                .into_iter()
                .map(|(level, message, created_at)| {
                    serde_json::json!({
                        "level": level, "message": message, "createdAt": created_at
                    })
                })
                .collect();
            Ok(Value::Array(logs))
        }),
        "ext_inspect" => {
            let path = arg("path")?;
            let mut info = extensions::inspect_source(std::path::Path::new(&path))?;
            let id = info
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let installed = db_handle(&app)?.get_extension(&id)?.is_some();
            if let Some(obj) = info.as_object_mut() {
                obj.insert("installed".into(), Value::Bool(installed));
                obj.insert(
                    "capabilities".into(),
                    serde_json::json!(extensions::CAPABILITIES),
                );
                obj.insert(
                    "defaultCapabilities".into(),
                    serde_json::json!(extensions::DEFAULT_CAPABILITIES),
                );
            }
            Ok(info)
        }
        "ext_inspect_from_url" => {
            let url = arg("url")?;
            let downloaded = extensions::download_source(&url)?;
            let result = extensions::inspect_source(&downloaded);
            let _ = std::fs::remove_file(&downloaded);
            let mut info = result?;
            let id = info
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let installed = db_handle(&app)?.get_extension(&id)?.is_some();
            if let Some(obj) = info.as_object_mut() {
                obj.insert("installed".into(), Value::Bool(installed));
                obj.insert(
                    "capabilities".into(),
                    serde_json::json!(extensions::CAPABILITIES),
                );
                obj.insert(
                    "defaultCapabilities".into(),
                    serde_json::json!(extensions::DEFAULT_CAPABILITIES),
                );
            }
            Ok(info)
        }
        "ext_test" => {
            let name = arg("name")?;
            let version = args
                .as_ref()
                .and_then(|a| a.get("version"))
                .and_then(|v| v.as_str())
                .unwrap_or("1.0.0");
            let pattern = arg("match_pattern")?;
            let js = args
                .as_ref()
                .and_then(|a| a.get("js"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let css = args
                .as_ref()
                .and_then(|a| a.get("css"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let manifest = serde_json::json!({
                "manifest_version": 1, "name": name, "version": version,
                "content_scripts": [{ "matches": [pattern],
                    "js": if js.trim().is_empty() { Vec::<String>::new() } else { vec!["content.js".to_string()] },
                    "css": if css.trim().is_empty() { Vec::<String>::new() } else { vec!["content.css".to_string()] } }]
            });
            extensions::Manifest::from_json(&manifest.to_string())?.validate()?;
            Ok(serde_json::json!({ "valid": true }))
        }
        "ext_add" => {
            let name = arg("name")?;
            let version = args
                .as_ref()
                .and_then(|a| a.get("version"))
                .and_then(|v| v.as_str())
                .unwrap_or("1.0.0");
            let match_pattern = arg("match_pattern")?;
            let js = args
                .as_ref()
                .and_then(|a| a.get("js"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let css = args
                .as_ref()
                .and_then(|a| a.get("css"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if js.trim().is_empty() && css.trim().is_empty() {
                return Err("cần nhập JavaScript hoặc CSS".into());
            }
            let temp = std::env::temp_dir().join(format!(
                "bytwina-ext-editor-{}",
                uuid::Uuid::new_v4().simple()
            ));
            std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
            let result = (|| {
                let manifest = serde_json::json!({
                    "manifest_version": 1,
                    "name": name,
                    "version": version,
                    "content_scripts": [{
                        "matches": [match_pattern],
                        "js": if js.trim().is_empty() { Vec::<String>::new() } else { vec!["content.js".to_string()] },
                        "css": if css.trim().is_empty() { Vec::<String>::new() } else { vec!["content.css".to_string()] },
                        "run_at": "document_end"
                    }]
                });
                std::fs::write(
                    temp.join("manifest.json"),
                    serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                if !js.trim().is_empty() {
                    std::fs::write(temp.join("content.js"), js).map_err(|e| e.to_string())?;
                }
                if !css.trim().is_empty() {
                    std::fs::write(temp.join("content.css"), css).map_err(|e| e.to_string())?;
                }
                let dir = extensions_dir(&app)?;
                let db = db_handle(&app)?;
                let outcome = extensions::install_source(&db, &temp, &dir, &[], None, false)?;
                reload_extensions(&app, &db);
                extensions::apply_to_tabs(&app, &state);
                Ok::<_, String>(
                    serde_json::json!({"id": outcome.id, "name": outcome.name, "version": outcome.version, "active": false}),
                )
            })();
            let _ = std::fs::remove_dir_all(&temp);
            result
        }
        "ext_install" => {
            let path = arg("path")?;
            let grants: Vec<String> = args
                .as_ref()
                .and_then(|a| a.get("grants"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let expected_sha256 = args
                .as_ref()
                .and_then(|a| a.get("expectedSha256"))
                .and_then(|v| v.as_str());
            let allow_unsafe = args
                .as_ref()
                .and_then(|a| a.get("allowUnsafe"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let dir = extensions_dir(&app)?;
            let db = db_handle(&app)?;
            let outcome = extensions::install_source(
                &db,
                std::path::Path::new(&path),
                &dir,
                &grants,
                expected_sha256,
                allow_unsafe,
            )?;
            reload_extensions(&app, &db);
            extensions::apply_to_tabs(&app, &state);
            Ok(serde_json::json!({
                "id": outcome.id,
                "name": outcome.name,
                "version": outcome.version,
                "active": false,
            }))
        }
        "ext_install_from_url" => {
            let url = arg("url")?;
            let grants: Vec<String> = args
                .as_ref()
                .and_then(|a| a.get("grants"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let expected_sha256 = args
                .as_ref()
                .and_then(|a| a.get("expectedSha256"))
                .and_then(|v| v.as_str());
            let allow_unsafe = args
                .as_ref()
                .and_then(|a| a.get("allowUnsafe"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let downloaded = extensions::download_source(&url)?;
            let dir = extensions_dir(&app)?;
            let db = db_handle(&app)?;
            let result = extensions::install_source(
                &db,
                &downloaded,
                &dir,
                &grants,
                expected_sha256,
                allow_unsafe,
            );
            let _ = std::fs::remove_file(&downloaded);
            let outcome = result?;
            reload_extensions(&app, &db);
            extensions::apply_to_tabs(&app, &state);
            Ok(serde_json::json!({
                "id": outcome.id,
                "name": outcome.name,
                "version": outcome.version,
                "active": false,
            }))
        }
        "ext_export" => {
            let id = arg("id")?;
            let dest = std::path::PathBuf::from(arg("path")?);
            let db = db_handle(&app)?;
            tauri::async_runtime::spawn_blocking(move || {
                extensions::export_source(&db, &id, &dest)
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok(Value::Null)
        }
        "ext_toggle" => {
            let id = arg("id")?;
            let active = matches!(arg("active").ok().as_deref(), Some("1") | Some("true"));
            let db = db_handle(&app)?;
            db.set_extension_active(&id, active)?;
            reload_extensions(&app, &db);
            extensions::apply_to_tabs(&app, &state);
            Ok(Value::Bool(active))
        }
        "ext_remove" => {
            let id = arg("id")?;
            let db = db_handle(&app)?;
            extensions::uninstall(&db, &id)?;
            reload_extensions(&app, &db);
            extensions::apply_to_tabs(&app, &state);
            Ok(Value::Null)
        }
        "ext_grant" => {
            let id = arg("id")?;
            let capability = arg("capability")?;
            let granted = matches!(arg("granted").ok().as_deref(), Some("1") | Some("true"));
            if extensions::DEFAULT_CAPABILITIES.contains(&capability.as_str()) {
                return Err("quyền mặc định không thể thu hồi".into());
            }
            if !extensions::CAPABILITIES.contains(&capability.as_str()) {
                return Err("capability không hỗ trợ".into());
            }
            let db = db_handle(&app)?;
            let row = db
                .get_extension(&id)?
                .ok_or_else(|| "không tìm thấy tiện ích".to_string())?;
            let manifest = extensions::Manifest::from_json(&row.manifest_json)?;
            if !manifest.permissions.contains(&capability)
                && !manifest.optional_permissions.contains(&capability)
            {
                return Err("tiện ích không khai báo quyền này".into());
            }
            db.grant_extension_permission(&id, &capability, granted)?;
            reload_extensions(&app, &db);
            extensions::apply_to_tabs(&app, &state);
            Ok(Value::Null)
        }
        "ext_storage_clear" => {
            let id = arg("id")?;
            let db = db_handle(&app)?;
            db.extension_storage_clear(&id)?;
            Ok(Value::Null)
        }
        // ===== M3: tải xuống =====
        "downloads_list" => with_db(&app, |db| db.list_downloads()),
        "downloads_clear" => with_db(&app, |db| {
            db.clear_downloads()?;
            Ok(())
        }),
        // Danh sách đang chạy (bảng Tải xuống mở giữa chừng vẫn thấy tiến độ).
        "downloads_active" => {
            let handle = app.state::<crate::downloads::DownloadState>();
            to_json(handle.list())
        }
        // Huỷ: chỉ xếp việc lên luồng UI; giao diện cập nhật qua sự kiện.
        "download_cancel" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            crate::downloads::cancel(&app, id);
            Ok(Value::Null)
        }
        // Tiếp tục sau gián đoạn (mất mạng): WebView2 chỉ cho Resume khi máy chủ
        // hỗ trợ Range, nên UI chỉ hiện nút khi `canResume`.
        "download_resume" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            crate::downloads::resume(&app, id);
            Ok(Value::Null)
        }
        // ===== M4: riêng tư và xóa dữ liệu =====
        "private_set" => {
            browser::apply_private(&app, &state, arg("on")? == "1");
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "clear_data" => {
            // chrome://settings/clearBrowserData: người dùng chọn khoảng thời gian.
            // Mặc định "all" để mọi lời gọi cũ không kèm range giữ nguyên hành vi.
            let range = arg("range").unwrap_or_else(|_| "all".to_string());
            let cutoff = match range.as_str() {
                "hour" => Some(now_secs() - 3_600),
                "day" => Some(now_secs() - 86_400),
                "week" => Some(now_secs() - 7 * 86_400),
                "all" => None,
                other => return Err(format!("khoảng thời gian không biết: {other}")),
            };
            with_db(&app, move |db| {
                let (history, downloads) = match cutoff {
                    Some(since) => (
                        Some(db.clear_history_older_than(since)?),
                        Some(db.clear_downloads_older_than(since)?),
                    ),
                    None => {
                        db.clear_history()?;
                        db.clear_downloads()?;
                        // Quên cả phiên: nếu không, đúng trang vừa xóa sẽ tự mở lại
                        // ở lần chạy sau.
                        db.clear_session()?;
                        (None, None)
                    }
                };
                Ok(serde_json::json!({
                    "range": range,
                    "history": history,
                    "downloads": downloads,
                }))
            })
        }
        // ===== M5: ghim tab và nhóm tab =====
        "pin_tab" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            state.set_pinned(id, arg("on")? == "1")?;
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "set_group" => {
            let id = arg("id")?.parse::<u32>().map_err(|_| "id không hợp lệ")?;
            let group = arg("group").unwrap_or_default();
            let group = group.trim();
            let value = if group.is_empty() {
                None
            } else {
                Some(group.chars().take(24).collect::<String>())
            };
            state.set_group(id, value)?;
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        // ===== Điều khoản =====
        "terms_status" => Ok(serde_json::json!({
            "accepted": terms::is_accepted(&app),
            "version": terms::TERMS_VERSION,
        })),
        "terms_accept" => {
            terms::accept(&app)?;
            browser::set_toolbar_full(false);
            browser::layout(&app, &state);
            if state.snapshot().tabs.is_empty() {
                let id = state.add_tab(navigation::HOME_URL.to_string());
                state.activate(id)?;
                browser::navigate_to(&app, &state, id, navigation::HOME_URL).await;
            }
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "terms_decline" => {
            app.exit(0);
            Ok(Value::Null)
        }
        // Menu ⋮: thoát bình thường (không đụng gì tới điều khoản).
        "exit" => {
            app.exit(0);
            Ok(Value::Null)
        }
        // Đưa focus về webview thanh công cụ (dùng khi mở bảng nổi/bảng lệnh).
        "toolbar_focus" => {
            if let Some(tb) = app.get_webview("toolbar") {
                tb.set_focus().map_err(|e| e.to_string())?;
            }
            Ok(Value::Null)
        }
        // F11: bật/tắt toàn màn hình cho cửa sổ chính.
        "fullscreen_toggle" => {
            let window = app
                .get_window("main")
                .ok_or("không tìm thấy cửa sổ chính")?;
            let on = window.is_fullscreen().map_err(|e| e.to_string())?;
            window.set_fullscreen(!on).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        // Lớp phủ vẽ trong toolbar (menu ⋮, Cài đặt, bảng phím tắt…): nới webview
        // toolbar khi mở. Bảng danh sách đi đường riêng bên dưới.
        "panel_open" => {
            browser::set_panel_open(&app, &state, arg("on")? == "1");
            Ok(Value::Null)
        }
        // Bảng danh sách là webview nổi riêng: trang phía sau vẫn hiện, không ẩn.
        "panel_show" => {
            let kind = arg("kind")?;
            if !PANEL_KINDS.contains(&kind.as_str()) {
                return Err(format!("không có bảng nào tên: {kind}"));
            }
            browser::show_panel(&app, &kind);
            Ok(Value::Null)
        }
        "panel_hide" => {
            browser::hide_panel(&app);
            Ok(Value::Null)
        }
        // Hàng phụ dưới navbar (thanh dấu trang) cao bao nhiêu px. Toolbar tự
        // quyết định hiện/ẩn, Rust chỉ cần biết để đẩy vùng nội dung xuống.
        "toolbar_extra" => {
            let px = arg("h")?.parse::<f64>().map_err(|_| "h không hợp lệ")?;
            browser::set_toolbar_extra(px);
            browser::relayout(&app, &state);
            Ok(Value::Null)
        }
        // ===== Bố cục tab, chia màn hình, workspace =====
        "tab_layout" => {
            let vertical = arg("layout")? == "vertical";
            with_db(&app, |db| {
                db.set_setting(
                    "tabLayout",
                    if vertical { "vertical" } else { "horizontal" },
                )?;
                Ok(())
            })?;
            browser::set_vertical(vertical);
            // Thanh công cụ đổi từ dải ngang sang cột trái: bỏ ghi nhớ hình học
            // rồi bố trí lại cả toolbar lẫn webview nội dung.
            browser::relayout(&app, &state);
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "split_set" => {
            let raw = arg("id")?;
            let id = if raw.is_empty() {
                None
            } else {
                Some(raw.parse::<u32>().map_err(|_| "id không hợp lệ")?)
            };
            state.set_split(id)?;
            // focus_tab hiện/tạo webview ô phải rồi xếp lại hai ô.
            if let Some(active) = state.active_id() {
                browser::focus_tab(&app, &state, active);
            }
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "workspace_set" => {
            let name = arg("name")?;
            let name = name.trim().to_string();
            if !browser::valid_workspace_name(&name) {
                return Err("tên workspace chỉ gồm chữ, số, '-' hoặc '_' (tối đa 24 ký tự)".into());
            }
            let previous = workspace_name(&app);
            with_db(&app, |db| {
                db.set_setting("workspace", &name)?;
                Ok(())
            })?;
            if previous != name {
                // `data_directory` chỉ có tác dụng lúc tạo webview: đóng hết
                // rồi mở lại tab đang hoạt động để nạp profile mới.
                let active = state.active_id();
                for id in state.tab_ids() {
                    browser::close_webview(&app, id);
                    state.mark_sleeping(id);
                }
                let _ = state.set_split(None);
                if let Some(id) = active {
                    browser::focus_tab(&app, &state, id);
                }
                browser::emit_state(&app, &state);
            }
            Ok(Value::Null)
        }
        "workspace_get" => with_db(&app, |db| db.get_setting("workspace")),
        // ===== M15: xóa dữ liệu theo tên miền =====
        "site_clear_data" => with_db(&app, |db| db.clear_history_for_host(&arg("host")?)),
        // ===== M10: danh sách đọc =====
        "reading_add" => with_db(&app, |db| {
            db.add_reading(&arg("title").unwrap_or_default(), &arg("url")?)?;
            Ok(())
        }),
        "reading_list" => with_db(&app, |db| db.list_reading()),
        "reading_remove" => with_db(&app, |db| {
            db.remove_reading(arg("id")?.parse().map_err(|_| "id không hợp lệ")?)
        }),
        // ===== Cài đặt: phóng to =====
        "zoom_set" => {
            let percent: f64 = arg("percent")?.parse().map_err(|_| "tỷ lệ không hợp lệ")?;
            if !(25.0..=500.0).contains(&percent) {
                return Err("tỷ lệ phải từ 25 đến 500".into());
            }
            with_db(&app, |db| {
                db.set_setting("zoom", &percent.to_string())?;
                Ok(Value::Null)
            })?;
            browser::apply_zoom(&app, &state);
            Ok(Value::Null)
        }
        // ===== Focus Mode =====
        "focus_mode_set" => {
            let on = arg("on")? == "1";
            browser::set_focus_mode(on);
            browser::relayout(&app, &state);
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        "focus_mode_get" => Ok(Value::Bool(browser::is_focus_mode())),
        // ===== Favicon Cache Service =====
        "favicon_get" => {
            let domain = arg("domain")?;
            with_db(&app, move |db| db.get_favicon(&domain))
        }
        "favicon_fetch" => {
            let domain = arg("domain")?;
            let app_clone = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let fetch_url = format!("https://www.google.com/s2/favicons?domain={domain}&sz=32");
                if let Ok(resp) = ureq::get(&fetch_url).call() {
                    let (_, body) = resp.into_parts();
                    let mut reader = body.into_reader();
                    use std::io::Read;
                    let mut bytes = Vec::new();
                    if reader.read_to_end(&mut bytes).is_ok() && !bytes.is_empty() {
                        let b64 = crate::passwords::encode(&bytes);
                        let data_url = format!("data:image/png;base64,{b64}");
                        let _ = with_db(&app_clone, move |db| {
                            db.set_favicon(&domain, &data_url)?;
                            Ok(())
                        });
                    }
                }
            });
            Ok(Value::Null)
        }
        // ===== M7: chẩn đoán =====
        "diagnostics" => {
            let db_available = app
                .try_state::<crate::db::DbState>()
                .map(|s| s.0.is_some())
                .unwrap_or(false);
            Ok(
                serde_json::to_value(crate::diagnostics::collect(db_available))
                    .unwrap_or(Value::Null),
            )
        }
        // ===== M4: chặn quảng cáo =====
        "adblock_status" => {
            let handle = app.state::<crate::filters::BlockerHandle>();
            to_json(handle.0.status())
        }
        "adblock_counts" => {
            let label = arg("label")?;
            let handle = app.state::<crate::filters::BlockerHandle>();
            Ok(serde_json::json!({
                "total": handle.0.blocked_count(),
                "page": handle.0.blocked_count_for_tab(&label),
            }))
        }
        "adblock_set" => {
            let on = arg("on")? == "1";
            let handle = app.state::<crate::filters::BlockerHandle>();
            handle.0.set_enabled(on);
            persist_setting(&app, "adblockEnabled", if on { "1" } else { "0" });
            // Trang đang mở phải thấy hiệu lực ngay: bật thì ẩn phần tử quảng cáo,
            // tắt thì trả lại những gì bộ lọc thẩm mỹ đã ẩn.
            refresh_cosmetic(&app);
            Ok(Value::Null)
        }
        "adblock_site" => {
            let host = arg("host")?;
            let off = arg("on")? == "1";
            let handle = app.state::<crate::filters::BlockerHandle>();
            handle.0.set_site_disabled(&host, off);
            refresh_cosmetic(&app);
            let sites = handle.0.disabled_sites();
            persist_setting(
                &app,
                "adblockDisabledSites",
                &serde_json::to_string(&sites).unwrap_or_default(),
            );
            Ok(Value::Null)
        }
        // Dựng lại engine tốn giây nên chạy ngoài luồng UI.
        // Tải danh sách + dựng lại engine: tốn giây nên chạy ngoài luồng UI.
        "adblock_update" => {
            let handle = app.state::<crate::filters::BlockerHandle>().0.clone();
            let downloaded = tauri::async_runtime::spawn_blocking(move || handle.update())
                .await
                .map_err(|e| e.to_string())??;
            // Ghi mốc vừa cập nhật: thiếu nó thì lần khởi động sau thấy mốc cũ và
            // tải lại toàn bộ danh sách ngay, dù người dùng vừa bấm cập nhật.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            persist_setting(&app, "adblockLastUpdate", &now.to_string());
            refresh_cosmetic(&app);
            Ok(serde_json::json!({ "downloaded": downloaded, "updated": now }))
        }
        // Bật/tắt một danh sách: dựng lại engine rồi áp lại bộ lọc thẩm mỹ cho các
        // tab đang mở, để thay đổi thấy được mà không phải tải lại trang.
        "adblock_list" => {
            let name = arg("name")?;
            let off = arg("off")? == "1";
            let handle = app.state::<crate::filters::BlockerHandle>().0.clone();
            handle.set_list_disabled(&name, off);
            let disabled = handle.disabled_lists();
            persist_setting(
                &app,
                "adblockListsOff",
                &serde_json::to_string(&disabled).unwrap_or_default(),
            );
            let lists = tauri::async_runtime::spawn_blocking(move || handle.reload())
                .await
                .map_err(|e| e.to_string())??;
            refresh_cosmetic(&app);
            Ok(serde_json::json!({ "lists": lists, "disabled": disabled }))
        }
        // Mở thư mục danh sách để người dùng thả file .txt của mình vào; đường dẫn
        // do Rust giữ, không nhận từ webview.
        "adblock_open_folder" => {
            let dir = app
                .state::<crate::filters::BlockerHandle>()
                .0
                .dir()
                .to_path_buf();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            tauri_plugin_opener::open_path(dir, None::<&str>).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "adblock_reload" => {
            let handle = app.state::<crate::filters::BlockerHandle>().0.clone();
            let lists = tauri::async_runtime::spawn_blocking(move || handle.reload())
                .await
                .map_err(|e| e.to_string())??;
            refresh_cosmetic(&app);
            Ok(serde_json::json!({ "lists": lists }))
        }
        "adblock_custom_get" => {
            let dir = app.state::<crate::filters::BlockerHandle>().0.status().dir;
            let path = std::path::PathBuf::from(dir).join("custom.txt");
            Ok(Value::String(
                std::fs::read_to_string(path).unwrap_or_default(),
            ))
        }
        "adblock_custom_set" => {
            let rules = arg("rules")?;
            if rules.len() > 2 * 1024 * 1024 {
                return Err("custom rules quá lớn (tối đa 2 MB)".into());
            }
            let dir = std::path::PathBuf::from(
                app.state::<crate::filters::BlockerHandle>().0.status().dir,
            );
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let path = dir.join("custom.txt");
            let tmp = dir.join("custom.txt.part");
            std::fs::write(&tmp, rules).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
            let handle = app.state::<crate::filters::BlockerHandle>().0.clone();
            let lists = tauri::async_runtime::spawn_blocking(move || handle.reload())
                .await
                .map_err(|e| e.to_string())??;
            refresh_cosmetic(&app);
            Ok(serde_json::json!({ "lists": lists }))
        }
        // ===== M12: hệ thống =====
        "autostart_get" => app
            .autolaunch()
            .is_enabled()
            .map(Value::Bool)
            .map_err(|e| e.to_string()),
        "autostart_set" => {
            let manager = app.autolaunch();
            let result = if arg("on")? == "1" {
                manager.enable()
            } else {
                manager.disable()
            };
            result.map_err(|e| format!("không đổi được khởi động cùng Windows: {e}"))?;
            Ok(Value::Null)
        }
        "open_default_apps" => open_default_apps_page(),
        // M14: tự cập nhật. Plugin chỉ được gọi từ đây (Rust), không cấp quyền
        // updater:* cho webview nào, nên trang web không tự tải/cài được.
        "update_check" => {
            let info = crate::update::check(app.clone()).await;
            Ok(serde_json::to_value(info).unwrap_or(Value::Null))
        }
        "update_check_startup" => {
            let result = crate::update::check_startup(app.clone()).await;
            Ok(serde_json::to_value(result).unwrap_or(Value::Null))
        }
        "update_install" => {
            crate::update::install(app.clone()).await?;
            Ok(Value::Bool(true))
        }
        "release_page_open" => {
            tauri_plugin_opener::open_url(
                "https://github.com/ninokiru/Bytwina-Browser/releases/latest",
                None::<&str>,
            )
            .map_err(|e| format!("không mở được trang tải cập nhật: {e}"))?;
            Ok(Value::Bool(true))
        }
        "settings_reset" => {
            with_db(&app, |db| {
                for (key, value) in DEFAULT_SETTINGS {
                    db.set_setting(key, value)?;
                }
                Ok(Value::Null)
            })?;
            // Đặt lại phải đổi cả hành vi đang chạy, không chỉ hàng trong CSDL.
            browser::set_vertical(false);
            browser::apply_zoom(&app, &state);
            if let Some(blocker) = app.try_state::<crate::filters::BlockerHandle>() {
                blocker.0.set_enabled(true);
            }
            if let Ok(db) = db_handle(&app) {
                reload_extensions(&app, &db);
                extensions::apply_to_tabs(&app, &state);
            }
            browser::relayout(&app, &state);
            browser::emit_state(&app, &state);
            Ok(Value::Null)
        }
        // ===== M12: quyền trang web =====
        "permission_list" => {
            let handle = app.state::<crate::permissions::PermissionsHandle>();
            to_json(handle.0.list())
        }
        "permission_respond" => {
            let id = arg("id")?.parse::<u64>().map_err(|_| "id không hợp lệ")?;
            let allowed = arg("allow")? == "1";
            let remember = arg("remember").unwrap_or_default() == "1";
            let prompt_info = {
                let handle = app.state::<crate::permissions::PermissionsHandle>();
                handle.0.take_prompt_info(id)
            };
            let Some((_label, origin, kind)) = prompt_info else {
                return Err("lời hỏi không còn tồn tại".into());
            };
            // Trả lời WebView2 trước: trang đang chờ deferral, không nên chờ ghi đĩa.
            answer_permission(&app, id, allowed)?;
            if remember {
                persist_rule(&app, &origin, kind, allowed)?;
            }
            Ok(Value::Null)
        }
        "permission_set" => {
            let allowed = arg("allow")? == "1";
            persist_rule(&app, &arg("origin")?, &arg("kind")?, allowed)
        }
        "permission_forget" => {
            let origin = checked_origin(&arg("origin")?)?;
            let json = {
                let handle = app.state::<crate::permissions::PermissionsHandle>();
                handle.0.forget(&origin)
            };
            persist_setting(&app, crate::permissions::SETTING_KEY, &json);
            Ok(Value::Null)
        }
        // ===== HTTP: cho phép theo origin (ADR-018) =====
        "http_answer" => {
            let allow = arg("allow")? == "1";
            let remember = arg("remember").unwrap_or_default() == "1";
            let pending = {
                let handle = app.state::<navigation::HttpGuard>();
                handle.take_pending()
            };
            // Người dùng đã đóng hộp thoại hoặc đổi tab: không còn gì để làm.
            let Some(pending) = pending else {
                return Err("lời hỏi không còn tồn tại".into());
            };
            if !allow {
                // Từ chối: chỉ bỏ yêu cầu, không thêm gì vào danh sách cho phép.
                return Ok(Value::Null);
            }
            {
                let handle = app.state::<navigation::HttpGuard>();
                handle.allow(&pending.origin);
                if remember {
                    persist_setting(&app, navigation::HTTP_SETTING_KEY, &handle.saved());
                }
            }
            // Mở lại đúng URL đang chờ. Tab có thể đã đóng trong lúc hỏi.
            if let Some(id) = browser::tab_id_of(&pending.label) {
                browser::navigate_to(&app, &state, id, &pending.url).await;
            }
            Ok(Value::Null)
        }
        // Danh sách này chỉ để xem và gỡ; thêm origin là việc của `http_answer`.
        "http_list" => {
            let handle = app.state::<navigation::HttpGuard>();
            to_json(handle.list())
        }
        "http_forget" => {
            let origin = arg("origin")?;
            if !navigation::is_http_origin(&origin) {
                return Err("origin HTTP không hợp lệ".into());
            }
            let handle = app.state::<navigation::HttpGuard>();
            handle.forget(&origin);
            persist_setting(&app, navigation::HTTP_SETTING_KEY, &handle.saved());
            Ok(Value::Null)
        }
        // ===== M11: kho mật khẩu mã hóa =====
        "password_status" => {
            let db = db_handle(&app)?;
            let configured = db.get_setting("vaultSalt").ok().flatten().is_some()
                && db.get_setting("vaultCheck").ok().flatten().is_some();
            let vault = app.state::<crate::passwords::PasswordVault>();
            let unlocked = vault.is_unlocked(vault_timeout(&db));
            Ok(serde_json::json!({
                "configured": configured,
                "unlocked": unlocked,
                "count": db.count_passwords().unwrap_or(0),
                "autoLock": vault_timeout(&db),
            }))
        }
        "password_setup" => {
            // Zeroizing: mật khẩu chủ chỉ là chuỗi tạm, không để nó nằm lại heap
            // sau khi đã dẫn xuất khóa.
            let master = zeroize::Zeroizing::new(arg("master")?);
            validate_master(master.as_str())?;
            let db = db_handle(&app)?;
            if db.get_setting("vaultSalt")?.is_some() {
                return Err("kho mật khẩu đã được thiết lập".into());
            }
            let salt = crate::passwords::new_salt();
            let key = crate::passwords::derive_key(master.as_str(), &salt)?;
            let check = crate::passwords::check_blob(&key)?;
            db.set_setting("vaultSalt", &crate::passwords::encode(&salt))?;
            db.set_setting("vaultCheck", &crate::passwords::encode(&check))?;
            app.state::<crate::passwords::PasswordVault>().unlock(key);
            Ok(serde_json::json!({ "ok": true }))
        }
        "password_unlock" => {
            let vault = app.state::<crate::passwords::PasswordVault>();
            vault.allow_unlock_attempt()?;
            let master = zeroize::Zeroizing::new(arg("master")?);
            let db = db_handle(&app)?;
            let salt = db
                .get_setting("vaultSalt")?
                .ok_or_else(|| "kho mật khẩu chưa được thiết lập".to_string())?;
            let check = db
                .get_setting("vaultCheck")?
                .ok_or_else(|| "kho mật khẩu chưa được thiết lập".to_string())?;
            let key =
                crate::passwords::derive_key(master.as_str(), &crate::passwords::decode(&salt)?)?;
            if let Err(error) =
                crate::passwords::verify_check(&key, &crate::passwords::decode(&check)?)
            {
                vault.record_unlock_failure();
                return Err(error);
            }
            vault.reset_unlock_failures();
            vault.unlock(key);
            Ok(serde_json::json!({ "ok": true }))
        }
        "password_lock" => {
            app.state::<crate::passwords::PasswordVault>().lock();
            Ok(Value::Null)
        }
        "password_autolock" => {
            let minutes: u64 = arg("minutes")?
                .parse()
                .map_err(|_| "số phút không hợp lệ")?;
            if minutes > 1440 {
                return Err("thời gian tự khóa tối đa 1440 phút".into());
            }
            with_db(&app, |db| {
                db.set_setting("vaultAutoLock", &minutes.to_string())?;
                Ok(Value::Null)
            })
        }
        "password_list" => with_vault(&app, |_key, db| to_json(db.list_passwords()?)),
        "password_add" => with_vault(&app, |key, db| {
            let field = |k: &str| optional_arg(&args, k);
            let blob = secret_blob(key, &field("password"), &field("note"))?;
            let id = db.add_password(&field("title"), &field("url"), &field("username"), &blob)?;
            Ok(serde_json::json!({ "id": id }))
        }),
        "password_update" => with_vault(&app, |key, db| {
            let id = arg("id")?.parse::<i64>().map_err(|_| "id không hợp lệ")?;
            let field = |k: &str| optional_arg(&args, k);
            let blob = secret_blob(key, &field("password"), &field("note"))?;
            db.update_password(
                id,
                &field("title"),
                &field("url"),
                &field("username"),
                &blob,
            )?;
            Ok(Value::Null)
        }),
        // Xóa/sửa mục vẫn phải hỏi khóa: khóa là bằng chứng "kho đang mở", không
        // phải thứ dùng đến khi ghi.
        "password_remove" => with_vault(&app, |_key, db| {
            let id = arg("id")?.parse::<i64>().map_err(|_| "id không hợp lệ")?;
            db.remove_password(id)?;
            Ok(Value::Null)
        }),
        "password_reveal" => with_vault(&app, |key, db| {
            let id = arg("id")?.parse::<i64>().map_err(|_| "id không hợp lệ")?;
            let plain = crate::passwords::open(key, &db.password_secret(id)?)?;
            let value: Value = serde_json::from_slice(&plain)
                .map_err(|_| "dữ liệu mật khẩu đã lưu bị hỏng".to_string())?;
            Ok(value)
        }),
        // Xóa kho không cần mật khẩu chủ: người dùng quên mật khẩu vẫn phải thoát
        // được khỏi trạng thái không dùng được. Thao tác này không làm lộ dữ liệu.
        "password_wipe" => {
            let db = db_handle(&app)?;
            db.clear_passwords()?;
            db.remove_setting("vaultSalt")?;
            db.remove_setting("vaultCheck")?;
            db.remove_setting("vaultAutoLock")?;
            app.state::<crate::passwords::PasswordVault>().lock();
            Ok(Value::Null)
        }
        // ===== M13: sao lưu và khôi phục CSDL =====
        "backup_create" => {
            let db = app
                .state::<crate::db::DbState>()
                .0
                .clone()
                .ok_or("lưu trữ chưa khả dụng")?;
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            // VACUUM đọc toàn bộ CSDL: chạy ở luồng nền để không đứng chắn UI.
            let info =
                tauri::async_runtime::spawn_blocking(move || crate::backup::create(&db, &dir))
                    .await
                    .map_err(|e| e.to_string())??;
            to_json(info)
        }
        "backup_list" => {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            to_json(crate::backup::list(&dir))
        }
        // Mở thẳng thư mục bản lưu: đường dẫn do Rust tự dựng, không nhận từ webview.
        "backup_open_folder" => {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let path = crate::backup::dir(&dir);
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "backup_restore" => {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            crate::backup::request_restore(&dir, &arg("name")?)?;
            Ok(Value::Null)
        }
        "backup_delete" => {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            crate::backup::delete(&dir, &arg("name")?)?;
            Ok(Value::Null)
        }
        other => Err(format!("lệnh không biết: {other}")),
    }
}

/// Lấy Db đã mở; lỗi rõ ràng khi CSDL không khả dụng.
fn db_handle(app: &AppHandle) -> Result<crate::db::Db, String> {
    app.try_state::<crate::db::DbState>()
        .and_then(|s| s.0.clone())
        .ok_or_else(|| "lưu trữ chưa khả dụng".to_string())
}

/// Thư mục cài tiện ích: `{app_data}/extensions`.
fn extensions_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("extensions"))
        .map_err(|e| format!("không xác định được thư mục dữ liệu: {e}"))
}

/// Nạp lại registry sau khi danh sách/quyền thay đổi.
fn reload_extensions(app: &AppHandle, db: &crate::db::Db) {
    if let Some(handle) = app.try_state::<extensions::ExtensionsHandle>() {
        handle.0.reload(db);
    }
}

/// Số phút tự khóa kho mật khẩu; 0 là không tự khóa.
fn vault_timeout(db: &crate::db::Db) -> u64 {
    db.get_setting("vaultAutoLock")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// Chạy `f` với khóa đang mở + Db. Khóa chỉ sống trong một lần gọi: trước đây
/// `unlocked_key` trả `[u8; 32]` bản sao, để lại dấu khóa trên heap suốt đời tiến
/// trình. Không gọi lại vào vault bên trong `f` (đang giữ khóa Mutex).
fn with_vault<R>(
    app: &AppHandle,
    f: impl FnOnce(&crate::passwords::SecretKey, &crate::db::Db) -> Result<R, String>,
) -> Result<R, String> {
    let db = db_handle(app)?;
    let timeout = vault_timeout(&db);
    app.state::<crate::passwords::PasswordVault>()
        .with_key(timeout, |key| f(key, &db))
}

fn optional_arg(args: &Option<Value>, key: &str) -> String {
    args.as_ref()
        .and_then(|a| a.get(key))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn validate_master(master: &str) -> Result<(), String> {
    let len = master.chars().count();
    if len < 8 {
        return Err("mật khẩu chủ phải có ít nhất 8 ký tự".into());
    }
    if len > 256 {
        return Err("mật khẩu chủ quá dài".into());
    }
    Ok(())
}

/// Đóng gói mật khẩu + ghi chú thành JSON rồi mã hóa bằng khóa chủ.
fn secret_blob(
    key: &crate::passwords::SecretKey,
    password: &str,
    note: &str,
) -> Result<Vec<u8>, String> {
    if password.is_empty() {
        return Err("mật khẩu không được để trống".into());
    }
    let value = serde_json::json!({ "password": password, "note": note });
    crate::passwords::seal(key, value.to_string().as_bytes())
}

/// Giá trị ghi khi người dùng bấm "Đặt lại cài đặt".
/// Cố ý KHÔNG gồm: `workspace` (dữ liệu người dùng tạo), `acceptedTermsVersion`
/// (sự đồng ý đã cho là sự thật pháp lý, không phải tuỳ chọn) và `language`
/// (đổi ngôn ngữ giao diện ngay giữa phiên sẽ gây bối rối).
const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("homeUrl", navigation::NEW_TAB_URL),
    ("searchEngine", "duckduckgo"),
    ("startupMode", "restore"),
    ("downloadDir", ""),
    ("zoom", "100"),
    ("theme", "system"),
    ("clearOnExit", "0"),
    ("sleepMinutes", "0"),
    ("tabLayout", "horizontal"),
    ("adblockEnabled", "1"),
    ("adblockDisabledSites", ""),
    ("extensionsPreview", "0"),
    ("vaultAutoLock", "15"),
];

/// Mở trang "Ứng dụng mặc định" của Windows, cách Chrome/Edge dùng thay vì tự ghi
/// đăng ký Association. Chuỗi cố định, không trộn dữ liệu người dùng vào lệnh.
#[cfg(target_os = "windows")]
fn open_default_apps_page() -> Result<Value, String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:defaultapps"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: không nhấp nháy cửa sổ console
        .spawn()
        .map(|_| Value::Null)
        .map_err(|e| format!("không mở được trang Cài đặt Windows: {e}"))
}

#[cfg(not(target_os = "windows"))]
fn open_default_apps_page() -> Result<Value, String> {
    Err("chỉ Windows mới có trang ứng dụng mặc định để mở".into())
}

/// Nhảy về luồng UI của tab để đặt trạng thái quyền và hoàn tất deferral.
#[cfg(target_os = "windows")]
fn answer_permission(app: &AppHandle, id: u64, allowed: bool) -> Result<(), String> {
    let handle = app.state::<crate::permissions::PermissionsHandle>();
    crate::permissions::webview2::respond(
        app,
        handle.inner(),
        id,
        crate::permissions::webview2::state_of(allowed),
    )
}

/// Nền tảng khác chưa có điểm nối COM: lời hỏi sẽ không bao giờ tới frontend,
/// nên hàm này chỉ tồn tại để bộ lệnh IPC dùng chung một đường.
/// Áp lại bộ lọc thẩm mỹ cho mọi tab đang mở (đổi danh sách/luật/công tắc).
/// Nền tảng khác chưa có điểm nối COM nên không có gì để áp.
#[cfg(target_os = "windows")]
fn refresh_cosmetic(app: &AppHandle) {
    crate::cosmetic::webview2::refresh_all(app);
}

#[cfg(not(target_os = "windows"))]
fn refresh_cosmetic(_app: &AppHandle) {}

#[cfg(not(target_os = "windows"))]
fn answer_permission(_app: &AppHandle, _id: u64, _allowed: bool) -> Result<(), String> {
    Ok(())
}

/// Ghi lựa chọn vào bảng nhớ trong bộ nhớ rồi xuống CSDL.
fn persist_rule(app: &AppHandle, origin: &str, kind: &str, allowed: bool) -> Result<Value, String> {
    let origin = checked_origin(origin)?;
    let key = crate::permissions::Kind::from_key(kind)
        .ok_or("loại quyền không biết")?
        .key();
    let json = {
        let handle = app.state::<crate::permissions::PermissionsHandle>();
        handle.0.decide(&origin, key, allowed)
    };
    persist_setting(app, crate::permissions::SETTING_KEY, &json);
    Ok(Value::Null)
}

/// Origin đến từ frontend nhưng vẫn phải kiểm tra: đây là khóa trong bảng quyền
/// của người dùng, không được là chuỗi bất kỳ (đường dẫn, query, userinfo).
fn checked_origin(origin: &str) -> Result<String, String> {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .ok_or("origin phải bắt đầu bằng http:// hoặc https://")?;
    if rest.is_empty() || rest.contains('/') || rest.contains('?') || rest.contains('#') {
        return Err("origin không hợp lệ".into());
    }
    Ok(origin.to_string())
}

/// Tên workspace đang lưu (rỗng: hồ sơ mặc định).
fn workspace_name(app: &AppHandle) -> String {
    app.try_state::<crate::db::DbState>()
        .and_then(|s| s.0.clone())
        .and_then(|db| db.get_setting("workspace").ok().flatten())
        .unwrap_or_default()
}

/// Ghi một cài đặt đơn giản, bỏ qua lỗi khi CSDL không khả dụng.
fn persist_setting(app: &AppHandle, key: &str, value: &str) {
    let key = key.to_string();
    let value = value.to_string();
    let _ = with_db(app, move |db| {
        db.set_setting(&key, &value)?;
        Ok(())
    });
}

/// Tiền tố tìm kiếm theo cài đặt `searchEngine` (mặc định DuckDuckGo).
fn search_prefix(app: &AppHandle) -> &'static str {
    let key = app
        .try_state::<crate::db::DbState>()
        .and_then(|s| s.0.clone())
        .and_then(|db| db.get_setting("searchEngine").ok().flatten())
        .unwrap_or_default();
    navigation::engine_prefix(&key)
}

fn with_db<R: serde::Serialize>(
    app: &AppHandle,
    f: impl FnOnce(&crate::db::Db) -> Result<R, String>,
) -> Result<Value, String> {
    let db = app
        .try_state::<crate::db::DbState>()
        .and_then(|s| s.0.clone())
        .ok_or_else(|| "lưu trữ chưa khả dụng".to_string())?;
    to_json(f(&db)?)
}

/// Mốc hiện tại theo giây từ epoch — cùng đơn vị với cột `visited_at`/`finished_at`.
fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn to_json<T: serde::Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}
