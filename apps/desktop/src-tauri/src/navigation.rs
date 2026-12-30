use std::collections::HashSet;
use std::sync::{Arc, Mutex, RwLock};

use tauri::webview::NewWindowResponse;
use tauri::Url;

/// Trang chủ mặc định khi mở tab mới.
pub const HOME_URL: &str = "https://example.com/";
/// Trang trống cho tab chưa bao giờ điều hướng (new tab page — hoàn thiện ở M5).
pub const NEW_TAB_URL: &str = "about:blank";

const SEARCH_ENGINE: &str = "https://duckduckgo.com/?q=";

/// Trang nội bộ nhận từ ô địa chỉ qua scheme `bytwina://`.
/// Không đăng ký protocol thật nào: `navigate` chặn chuỗi này trước khi nó tới
/// `to_url_with`, nếu không nó sẽ thành một truy vấn tìm kiếm (xem to_url_with).
#[derive(Debug, PartialEq, Eq)]
pub enum Internal {
    /// Bảng hoặc hành động mà toolbar đã biết, mở theo đúng tên này.
    Known(&'static str),
    /// Đúng scheme nhưng không có trang nào trùng tên.
    Unknown,
}

/// Nhận dạng `bytwina://<tên>`. Scheme và tên trang không phân biệt hoa thường.
pub fn internal_page(input: &str) -> Option<Internal> {
    let (scheme, rest) = input.trim().split_once("://")?;
    if !scheme.eq_ignore_ascii_case("bytwina") {
        return None;
    }
    let name = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let page = match name.as_str() {
        "settings" => "settings",
        "history" => "history",
        "downloads" => "downloads",
        "bookmarks" => "bookmarks",
        "reading" => "reading",
        "dictionary" => "dictionary",
        "newtab" => "newtab",
        "extensions" => "extensions",
        "scratch" => "scratch",
        _ => return Some(Internal::Unknown),
    };
    Some(Internal::Known(page))
}

/// Tên trang nội bộ nếu chuỗi là `bytwina://<tên>` đã biết.
/// Dùng để tab nội bộ nhận ra chính mình mà không phải tạo webview nội dung.
pub fn internal_page_name(input: &str) -> Option<&'static str> {
    match internal_page(input) {
        Some(Internal::Known(page)) => Some(page),
        _ => None,
    }
}

/// Chuyển ô nhập địa chỉ thành URL tuyệt đối:
/// - có scheme http/https → chuẩn hóa qua url::Url (host chữ thường, giữ đường dẫn);
/// - scheme khác (file, javascript, data…) → từ chối, coi như tìm kiếm;
/// - trông như tên miền (không khoảng trắng, có dấu chấm) → https;
/// - còn lại → tìm kiếm DuckDuckGo.
///
/// Như `to_url_with`, dùng công cụ tìm kiếm mặc định (DuckDuckGo).
#[allow(dead_code)]
pub fn to_url(input: &str) -> String {
    to_url_with(input, SEARCH_ENGINE)
}

/// Chuyển ô nhập thành URL; `engine` là tiền tố tìm kiếm (xem `engine_prefix`).
pub fn to_url_with(input: &str, engine: &str) -> String {
    let input = input.trim();
    if input.is_empty() {
        return NEW_TAB_URL.to_string();
    }
    // Trang chủ mặc định và nút Home nay trỏ tới thẻ mới. Không có nhánh này
    // thì "about:blank" bị coi là từ khóa và thành một lượt tìm kiếm.
    if input.eq_ignore_ascii_case("about:blank") {
        return NEW_TAB_URL.to_string();
    }
    // Hỗ trợ Search Engine Shortcuts: !g (Google), !d (DuckDuckGo), !b (Bing), !y (YouTube), !w (Wikipedia)
    if let Some(rest) = input.strip_prefix('!') {
        if let Some((prefix, query)) = rest.split_once(' ') {
            let q = urlencode(query.trim());
            match prefix.to_ascii_lowercase().as_str() {
                "g" => return format!("https://www.google.com/search?q={q}"),
                "d" => return format!("https://duckduckgo.com/?q={q}"),
                "b" => return format!("https://www.bing.com/search?q={q}"),
                "y" => return format!("https://www.youtube.com/results?search_query={q}"),
                "w" => return format!("https://en.wikipedia.org/wiki/Special:Search?search={q}"),
                _ => {}
            }
        }
    }
    let search = |s: &str| format!("{engine}{}", urlencode(s));
    if let Some(pos) = input.find("://") {
        let scheme = input[..pos].to_ascii_lowercase();
        // url::Url chỉ cho phép http/https vào webview nội dung.
        if scheme == "http" || scheme == "https" {
            // Origin của chính ứng dụng: coi như tìm kiếm, không mở trong tab.
            if is_app_origin_str(input) {
                return search(input);
            }
            // HTTPS-first (ADR-003): nâng cấp http lên https, trừ localhost để phát triển.
            return Url::parse(input)
                .map(|mut u| {
                    if u.scheme() == "http" && !is_local(&u) {
                        let _ = u.set_scheme("https");
                    }
                    u.to_string()
                })
                .unwrap_or_else(|_| search(input));
        }
        return search(input);
    }
    let looks_like_domain = !input.contains(char::is_whitespace)
        && !input.starts_with('.')
        && (input.contains('.') || looks_like_host_port(input));
    if looks_like_domain {
        // localhost và 127.0.0.1 thường chỉ chạy http khi phát triển.
        let scheme = if input_is_local(input) {
            "http"
        } else {
            "https"
        };
        Url::parse(&format!("{scheme}://{input}"))
            .map(|u| u.to_string())
            .unwrap_or_else(|_| search(input))
    } else {
        search(input)
    }
}

/// `host:port` không có scheme, ví dụ `localhost:3000` hoặc `127.0.0.1:8000`.
fn looks_like_host_port(input: &str) -> bool {
    match input.rsplit_once(':') {
        Some((host, port)) => {
            !host.is_empty()
                && !host.contains(':')
                && !port.is_empty()
                && port.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

/// Phần host (bỏ cổng và đường dẫn) của chuỗi nhập chưa có scheme.
fn host_of_input(input: &str) -> &str {
    let after_scheme = input
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(input);
    let end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    after_scheme[..end].split(':').next().unwrap_or("")
}

fn input_is_local(input: &str) -> bool {
    host_of_input(input).eq_ignore_ascii_case("localhost") || host_of_input(input) == "127.0.0.1"
}

/// Tiền tố URL của công cụ tìm kiếm theo khóa cài đặt `searchEngine`; khóa lạ → DuckDuckGo.
pub fn engine_prefix(key: &str) -> &'static str {
    match key {
        "google" => "https://www.google.com/search?q=",
        "bing" => "https://www.bing.com/search?q=",
        "brave" => "https://search.brave.com/search?q=",
        "ecosia" => "https://www.ecosia.org/search?q=",
        "startpage" => "https://www.startpage.com/sp/search?query=",
        "yahoo" => "https://search.yahoo.com/search?p=",
        _ => SEARCH_ENGINE,
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_gets_https() {
        assert_eq!(to_url("example.com"), "https://example.com/");
        assert_eq!(to_url("  Example.COM/path "), "https://example.com/path");
    }

    /// Chuỗi nội bộ phải được nhận ra TRƯỚC khi to_url_with biến nó thành tìm kiếm.
    #[test]
    fn internal_pages_recognized() {
        assert_eq!(
            internal_page("bytwina://settings"),
            Some(Internal::Known("settings"))
        );
        assert_eq!(
            internal_page("  BYTWINA://History/  "),
            Some(Internal::Known("history"))
        );
        assert_eq!(internal_page("bytwina://nope"), Some(Internal::Unknown));
        assert_eq!(internal_page("bytwina://"), Some(Internal::Unknown));
        assert_eq!(internal_page("https://example.com"), None);
        assert_eq!(internal_page("example.com"), None);
    }

    /// Origin của chính app mà vào được tab là leo thang đặc quyền: ở đó trang
    /// bên ngoài được Tauri coi là "cục bộ" và gọi được mọi lệnh IPC.
    #[test]
    fn app_origin_never_reaches_a_tab() {
        let app_page = "https://tauri.localhost/index.html";
        // Ô địa chỉ: coi như tìm kiếm, không điều hướng.
        assert_eq!(
            to_url(app_page),
            format!("{SEARCH_ENGINE}{}", urlencode(app_page))
        );
        assert!(!page_navigation_allowed(&Url::parse(app_page).unwrap()));
        assert!(!page_navigation_allowed(
            &Url::parse("http://ipc.localhost/").unwrap()
        ));
        // Trang thường và cổng phát triển vẫn đi qua.
        assert!(page_navigation_allowed(
            &Url::parse("https://news.example/").unwrap()
        ));
        assert!(page_navigation_allowed(
            &Url::parse("http://localhost:3000/").unwrap()
        ));
    }

    #[test]
    fn explicit_http_upgraded_except_localhost() {
        assert_eq!(to_url("http://example.com"), "https://example.com/");
        assert_eq!(to_url("http://localhost:8000/a"), "http://localhost:8000/a");
        // url::Url chuẩn hóa scheme + host sang chữ thường, giữ nguyên đường dẫn.
        assert_eq!(
            to_url("HTTPS://Example.com/Path"),
            "https://example.com/Path"
        );
    }

    #[test]
    fn dangerous_schemes_become_search() {
        assert!(to_url("javascript:alert(1)").starts_with(SEARCH_ENGINE));
        assert!(to_url("file:///C:/Windows").starts_with(SEARCH_ENGINE));
        assert!(to_url("data:text/html,<h1>x</h1>").starts_with(SEARCH_ENGINE));
    }

    #[test]
    fn plain_text_becomes_search() {
        assert!(to_url("qoder ai").starts_with(SEARCH_ENGINE));
        assert!(to_url("ghe").starts_with(SEARCH_ENGINE));
        assert!(to_url("note:abc").starts_with(SEARCH_ENGINE));
    }

    #[test]
    fn host_with_port_becomes_url() {
        assert_eq!(to_url("localhost:3000"), "http://localhost:3000/");
        assert_eq!(to_url("127.0.0.1:8000/a"), "http://127.0.0.1:8000/a");
        assert_eq!(to_url("example.com:8080"), "https://example.com:8080/");
    }

    #[test]
    fn empty_is_new_tab() {
        assert_eq!(to_url("   "), NEW_TAB_URL);
    }

    /// Trang chủ mặc định là thẻ mới: gõ/nút Home đưa "about:blank" phải ra
    /// thẻ mới, không được biến thành một lượt tìm kiếm DuckDuckGo.
    #[test]
    fn about_blank_is_new_tab() {
        assert_eq!(to_url("about:blank"), NEW_TAB_URL);
        assert_eq!(to_url("ABOUT:BLANK"), NEW_TAB_URL);
        assert_eq!(to_url(" about:blank "), NEW_TAB_URL);
    }

    #[test]
    fn page_policy_is_https_first() {
        let u = |s: &str| Url::parse(s).unwrap();
        assert!(page_navigation_allowed(&u("https://example.com/")));
        assert!(!page_navigation_allowed(&u("http://example.com/")));
        assert!(page_navigation_allowed(&u("http://localhost:8000/")));
        assert!(!page_navigation_allowed(&u("file:///C:/x")));
        assert!(!page_navigation_allowed(&u("javascript:alert(1)")));
        assert!(!page_navigation_allowed(&u("https://ad.doubleclick.net/")));
        assert!(page_navigation_allowed(&u("about:blank")));
    }

    #[test]
    fn blocklist_matches_subdomains_only() {
        assert!(is_blocked_host(
            &Url::parse("https://ad.doubleclick.net/x").unwrap()
        ));
        assert!(is_blocked_host(
            &Url::parse("https://doubleclick.net/").unwrap()
        ));
        assert!(!is_blocked_host(
            &Url::parse("https://notdoubleclick.net/").unwrap()
        ));
        assert!(!is_blocked_host(
            &Url::parse("https://example.com/").unwrap()
        ));
    }

    #[test]
    fn urlencoding_spaces_and_utf8() {
        assert_eq!(urlencode("a b"), "a%20b");
        assert_eq!(urlencode("dà"), "d%C3%A0");
    }
}

/// M4: danh sách chặn quảng cáo/theo dõi tối thiểu, khớp theo hậu tố tên miền.
/// Đây KHÔNG phải filter list được bảo trì. Hiện chỉ áp dụng cho popup;
/// chặn tài nguyên trong trang cần WebResourceRequested (chưa có trong Tauri stable).
const BLOCKED_HOST_SUFFIXES: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "taboola.com",
    "outbrain.com",
    "scorecardresearch.com",
    "criteo.com",
    "adnxs.com",
];

pub fn is_blocked_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    BLOCKED_HOST_SUFFIXES
        .iter()
        .any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

fn is_local(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost") | Some("127.0.0.1"))
}

/// Chính sách điều hướng trong trang (ADR-003, HTTPS-first):
/// - https: cho phép, trừ tên miền trong danh sách chặn;
/// - http: chỉ cho localhost (trang http khác bị chặn);
/// - about:blank: cho phép (trang trống của tab mới);
/// - mọi giao thức khác (file, javascript, data...): không cho.
///
/// Không ghi URL vào nhật ký khi chặn.
pub fn page_navigation_allowed(url: &Url) -> bool {
    let allowed = match url.scheme() {
        "https" => !is_blocked_host(url) && !is_app_origin(url),
        "http" => is_local(url) && !is_blocked_host(url) && !is_app_origin(url),
        "about" => url.as_str() == "about:blank",
        _ => false,
    };
    if !allowed {
        crate::diagnostics::log("info", "điều hướng trong trang bị chặn theo chính sách");
    }
    allowed
}

/// Origin của chính ứng dụng (asset protocol trên Windows: `*.tauri.localhost`,
/// `ipc.localhost`). Không bao giờ được nạp vào tab nội dung: ở origin đó, trang
/// bên ngoài đi vào được sẽ là "trang cục bộ" theo cách Tauri xét ACL và gọi được
/// mọi lệnh IPC — kể cả kho mật khẩu và spawn tiến trình.
/// `localhost` trần vẫn được phép vì đó là cổng phát triển (ADR-011).
fn is_app_origin(url: &Url) -> bool {
    url.host_str()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .ends_with(".localhost")
}

/// Bản dùng cho chuỗi thô (ô địa chỉ chưa chắc parse được thành URL hợp lệ).
fn is_app_origin_str(input: &str) -> bool {
    url::Url::parse(input).is_ok_and(|u| is_app_origin(&u))
}

/// window.open / target=_blank: không tạo cửa sổ riêng, không âm thầm nạp trang
/// vào tab hiện hành. Ghi URL vào hàng đợi `pending_popups`; toolbar đọc và mở
/// thành tab nền mới qua IPC. Hàng đợi chặn webview độc hại spam tab mới.
#[derive(Default)]
pub struct PopupQueue {
    urls: Arc<Mutex<Vec<String>>>,
}

impl PopupQueue {
    pub fn push(&self, url: Url) {
        let mut q = self.urls.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() < 16 {
            q.push(url.into());
        }
    }

    /// Lấy toàn bộ URL đang chờ và xóa hàng đợi.
    pub fn drain(&self) -> Vec<String> {
        let mut q = self.urls.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *q)
    }
}

/// Handler on_new_window: từ chối mọi cửa sổ mới của WebView2 (`Deny`), nhưng
/// URL hợp lệ được đưa vào hàng đợi để toolbar mở thành **tab nền**. Hàng đợi
/// giới hạn 16 mục nên trang spam `window.open` không tạo được vô số tab.
/// Mở nền nghĩa là không che toolbar và không cướp focus khỏi trang hiện tại.
pub fn handle_new_window<R: tauri::Runtime>(queue: &PopupQueue, url: Url) -> NewWindowResponse<R> {
    if page_navigation_allowed(&url) {
        queue.push(url);
    }
    NewWindowResponse::Deny
}

/// Khoá CSDL của danh sách origin HTTP người dùng đã cho phép (mảng JSON).
pub const HTTP_SETTING_KEY: &str = "httpAllowedOrigins";

/// Một yêu cầu mở trang HTTP đang chờ người dùng trả lời.
#[derive(Debug, Clone)]
pub struct PendingHttp {
    /// Nhãn webview (`tab-N`) sẽ được điều hướng lại nếu người dùng đồng ý.
    pub label: String,
    /// Origin dạng `http://host[:port]` — đây là thứ được ghi nhớ.
    pub origin: String,
    /// URL đầy đủ người dùng muốn mở.
    pub url: String,
}

/// Cổng cho HTTP không mã hoá (chính sách HTTPS-first, ADR-011/ADR-018).
///
/// Trước đây mọi URL `http` ngoài localhost bị chặn thẳng và im lặng, nên trang
/// nội bộ của router, máy in, NAS… không mở được và người dùng không hiểu vì sao.
/// Nay mặc định vẫn chặn, nhưng hỏi một lần cho từng origin và có thể nhớ.
#[derive(Default)]
pub struct HttpGuard {
    /// Origin đã được cho phép. Giữ trong bộ nhớ vì callback `on_navigation` chạy
    /// trên luồng UI: không được đọc đĩa hay CSDL ở đó.
    allowed: RwLock<HashSet<String>>,
    /// Yêu cầu đang chờ. Chỉ một cái, để trang tự chuyển hướng liên tục không
    /// mở được hàng loạt hộp thoại.
    pending: Mutex<Option<PendingHttp>>,
}

impl HttpGuard {
    /// Nạp danh sách đã lưu; đầu vào hỏng hoặc rỗng đều cho danh sách rỗng.
    pub fn from_saved(raw: &str) -> Self {
        let mut set = HashSet::new();
        if let Ok(list) = serde_json::from_str::<Vec<String>>(raw) {
            for origin in list {
                // Chỉ nhận origin http: danh sách này không được phép nới HTTPS.
                if is_http_origin(&origin) {
                    set.insert(origin);
                }
            }
        }
        Self {
            allowed: RwLock::new(set),
            pending: Mutex::new(None),
        }
    }

    /// Danh sách origin đang cho phép, đã sắp xếp (cho CSDL và mục Cài đặt).
    pub fn list(&self) -> Vec<String> {
        let mut list: Vec<String> = self
            .allowed
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect();
        list.sort_unstable();
        list
    }

    /// Chuỗi JSON để ghi vào CSDL (đã sắp xếp nên dễ so sánh).
    pub fn saved(&self) -> String {
        serde_json::to_string(&self.list()).unwrap_or_else(|_| "[]".to_string())
    }

    /// Bỏ một origin khỏi danh sách cho phép (nút trong Cài đặt).
    pub fn forget(&self, origin: &str) {
        self.allowed
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(origin);
    }

    /// Người dùng đã cho phép origin của URL này chưa.
    pub fn allows(&self, url: &Url) -> bool {
        let Some(origin) = http_origin(url) else {
            return false;
        };
        self.allowed
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&origin)
    }

    /// Cho phép một origin trong phiên này (ghi đĩa là việc của lệnh IPC).
    pub fn allow(&self, origin: &str) {
        self.allowed
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(origin.to_string());
    }

    /// Ghi nhận yêu cầu đang chờ. `true` nghĩa là phải báo toolbar; trùng yêu cầu
    /// cũ (cùng tab, cùng origin) thì im lặng để trang không spam hộp thoại.
    pub fn request(&self, label: &str, url: &Url, origin: &str) -> bool {
        let mut slot = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        if slot
            .as_ref()
            .is_some_and(|p| p.label == label && p.origin == origin)
        {
            return false;
        }
        *slot = Some(PendingHttp {
            label: label.to_string(),
            origin: origin.to_string(),
            url: url.to_string(),
        });
        true
    }

    /// Lấy yêu cầu đang chờ ra khỏi hàng đợi (người dùng vừa trả lời).
    pub fn take_pending(&self) -> Option<PendingHttp> {
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }
}

/// Origin `http://host[:port]` của URL, `None` khi không phải http.
///
/// Tự ghép chuỗi thay vì dùng `Url::origin()` để khoá ổn định và dễ đọc trong
/// CSDL; cổng mặc định (80) không được ghi vào khoá.
pub fn http_origin(url: &Url) -> Option<String> {
    if url.scheme() != "http" {
        return None;
    }
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("http://{host}:{port}"),
        None => format!("http://{host}"),
    })
}

/// URL này có cần hỏi trước khi mở (http ngoài localhost, không bị chặn, không
/// phải origin của chính ứng dụng).
pub fn http_needs_permission(url: &Url) -> bool {
    url.scheme() == "http" && !is_local(url) && !is_blocked_host(url) && !is_app_origin(url)
}

/// Chuỗi có đúng dạng origin http (`http://host[:port]`) mà app được phép nhớ.
///
/// Khác `http_needs_permission`: đây là kiểm tra chuỗi đọc từ CSDL hoặc từ lệnh
/// IPC, nên phải khớp CHÍNH XÁC dạng đã ghi (`http://host` chứ không phải URL có
/// đường dẫn) — tránh ghi vào danh sách một giá trị không bao giờ khớp lúc so.
pub fn is_http_origin(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    http_needs_permission(&url) && http_origin(&url).as_deref() == Some(value)
}

#[cfg(test)]
mod http_tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).expect("URL mẫu phải hợp lệ")
    }

    #[test]
    fn origin_keeps_scheme_host_and_explicit_port() {
        let plain = http_origin(&url("http://Example.COM/a?b#c"));
        assert_eq!(plain.as_deref(), Some("http://example.com"));
        let port = http_origin(&url("http://example.com:8080/x"));
        assert_eq!(port.as_deref(), Some("http://example.com:8080"));
        assert_eq!(http_origin(&url("https://example.com/")), None);
    }

    #[test]
    fn local_and_https_never_ask() {
        assert!(!http_needs_permission(&url("http://localhost:5173/")));
        assert!(!http_needs_permission(&url("http://127.0.0.1/")));
        assert!(!http_needs_permission(&url("https://example.com/")));
        assert!(http_needs_permission(&url("http://192.168.1.1/")));
    }

    #[test]
    fn allow_and_request_are_per_origin() {
        let guard = HttpGuard::default();
        let target = url("http://192.168.1.1/admin");
        let origin = http_origin(&target).unwrap();
        assert!(!guard.allows(&target));
        assert!(guard.request("tab-3", &target, &origin));
        // Cùng tab, cùng origin: không hỏi lại.
        assert!(!guard.request("tab-3", &target, &origin));
        // Tab khác thì vẫn hỏi (mỗi tab đang mở một trang khác nhau).
        assert!(guard.request("tab-4", &target, &origin));
        guard.allow(&origin);
        assert!(guard.allows(&target));
        assert!(!guard.allows(&url("http://192.168.1.1:8080/")));
    }

    #[test]
    fn saved_round_trips_and_ignores_bad_entries() {
        let guard = HttpGuard::from_saved("[\"http://a.example\",\"https://b.example\",\"rác\"]");
        assert!(
            guard.allows(&url("http://a.example/")),
            "chỉ origin http hợp lệ được giữ"
        );
        assert!(guard.saved().contains("http://a.example"));
        assert!(!guard.saved().contains("b.example"));
        assert_eq!(HttpGuard::from_saved("không phải JSON").saved(), "[]");
    }

    #[test]
    fn only_canonical_http_origin_is_accepted() {
        assert!(is_http_origin("http://nas.local"));
        assert!(is_http_origin("http://192.168.1.1:8080"));
        assert!(!is_http_origin("http://nas.local/"));
        assert!(!is_http_origin("http://localhost:5173"));
        assert!(!is_http_origin("https://example.com"));
        assert!(!is_http_origin("rác"));
    }

    #[test]
    fn forget_removes_only_that_origin() {
        let guard = HttpGuard::default();
        guard.allow("http://a.example");
        guard.allow("http://b.example");
        assert_eq!(guard.list(), vec!["http://a.example", "http://b.example"]);
        guard.forget("http://a.example");
        assert_eq!(guard.list(), vec!["http://b.example"]);
        assert!(!guard.allows(&url("http://a.example/")));
        assert!(!guard.saved().contains("a.example"));
    }

    #[test]
    fn pending_is_taken_once() {
        let guard = HttpGuard::default();
        let target = url("http://nas.local/");
        let origin = http_origin(&target).unwrap();
        assert!(guard.request("tab-1", &target, &origin));
        let pending = guard.take_pending().expect("phải có yêu cầu đang chờ");
        assert_eq!(pending.origin, "http://nas.local");
        assert_eq!(pending.url, "http://nas.local/");
        assert!(guard.take_pending().is_none());
    }
}
