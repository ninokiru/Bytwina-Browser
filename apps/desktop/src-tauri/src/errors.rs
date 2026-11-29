//! Trang lỗi điều hướng cho tab nội dung (ADR-018).
//!
//! WebView2 giữ nguyên tài liệu cũ khi điều hướng thất bại: người dùng bấm một
//! liên kết hỏng và màn hình vẫn là trang trước đó, không có dấu hiệu gì đã xảy
//! ra chuyện gì. Mô-đun này thay nội dung tài liệu bằng một trang lỗi tối giản:
//! URL, lý do ngắn, và liên kết thử lại.
//!
//! Vì sao KHÔNG dùng `NavigateToString`: nó tạo thêm một mục lịch sử cho nội dung
//! sinh ra, nên nút Back phải bấm hai lần mới thoát khỏi trang lỗi, và nó còn
//! chạy qua `on_navigation`/`on_page_load` như một lần tải thật (ghi nhầm vào
//! lịch sử duyệt web). Ghi đè DOM thì không sinh thêm mục lịch sử nào.

pub mod webview2;

/// Tiêu đề trang lỗi; cũng dùng để đặt `document.title` (tên tab).
pub const TITLE: &str = "Không mở được trang";

const HINT: &str = "Kiểm tra kết nối mạng hoặc địa chỉ rồi thử lại. \
                   Check your connection or the address, then try again.";
const RETRY: &str = "Thử lại / Retry";

const STYLE: &str = r#"
  :root { color-scheme: light dark; }
  body { margin: 0; font: 15px/1.55 system-ui, "Segoe UI", sans-serif; background: #f6f7f9; color: #1c1f23; }
  @media (prefers-color-scheme: dark) { body { background: #17191c; color: #e6e8eb; } }
  main { max-width: 620px; margin: 12vh auto 0; padding: 0 24px; }
  h1 { margin: 0 0 10px; font-size: 21px; }
  .url { margin: 0 0 6px; font-size: 13px; color: #5a616b; word-break: break-all; }
  .detail { margin: 0 0 14px; font-size: 13px; color: #5a616b; }
  .hint { margin: 0 0 16px; }
  .retry { display: inline-block; padding: 8px 16px; border-radius: 10px; background: #2f6feb; color: #fff; font-weight: 600; text-decoration: none; }
"#;

/// Có nên hiện trang lỗi cho lần tải này không.
///
/// Bỏ qua hai trường hợp:
/// - `about:blank` (và URL rỗng): tab mới chưa điều hướng, hiện lỗi là báo sai;
/// - điều hướng bị huỷ (`canceled` = `COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED`):
///   xảy ra khi người dùng đổi tab, đóng tab, hoặc bấm liên kết khác trong lúc
///   trang đang tải — lần tải cũ bị huỷ chứ không phải hỏng.
pub fn should_report(url: &str, canceled: bool) -> bool {
    !canceled && !url.is_empty() && url != "about:blank"
}

/// Thoát ký tự HTML cho URL và lý do (URL do trang quyết định, không được tin).
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Nội dung thay cho `document.documentElement.innerHTML`.
///
/// Chỉ là một mảnh HTML (không có `<html>`/`<head>`): gán vào `innerHTML` của
/// `documentElement` thì thẻ tài liệu bị bỏ qua, còn `<style>` vẫn áp dụng.
pub fn page_html(url: &str, detail: &str) -> String {
    format!(
        "<style>{style}</style>\
         <main><h1>{title}</h1>\
         <p class=\"url\">{url}</p>\
         <p class=\"detail\">{detail}</p>\
         <p class=\"hint\">{hint}</p>\
         <a class=\"retry\" href=\"{href}\">{retry}</a></main>",
        style = STYLE,
        title = TITLE,
        url = escape_html(url),
        detail = escape_html(detail),
        hint = HINT,
        href = escape_html(url),
        retry = RETRY,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_and_canceled_are_not_errors() {
        assert!(!should_report("about:blank", false));
        assert!(!should_report("", false));
        assert!(!should_report("https://example.com/", true));
        assert!(should_report("https://example.com/", false));
    }

    #[test]
    fn html_is_escaped() {
        assert_eq!(escape_html("a&b<c>\"d'"), "a&amp;b&lt;c&gt;&quot;d&#39;");
    }

    #[test]
    fn page_html_carries_url_and_detail() {
        let html = page_html("https://a.example/x?a=1&b=2", "Không kết nối được");
        assert!(html.contains("https://a.example/x?a=1&amp;b=2"));
        assert!(html.contains("Không kết nối được"));
        assert!(html.contains(TITLE));
        // Không có thẻ tài liệu: mảnh này được gán vào innerHTML.
        assert!(!html.contains("<html"));
    }
}
