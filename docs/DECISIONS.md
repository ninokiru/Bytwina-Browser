# Quyết định kiến trúc (ADR)

Kế hoạch chia mốc M0–M15 đã bỏ; số mốc còn trong tiêu đề ADR chỉ là mốc lịch sử,
không còn dùng để lập kế hoạch. Việc còn mở xem [ROADMAP.md](ROADMAP.md).

## ADR-001: Dùng Window::add_child để đặt WebView2 native trong cửa sổ

- **Trạng thái:** Chấp nhận cho M0–M2; cần đánh giá lại trước production.
- **Bối cảnh:** Trình duyệt phải dùng WebView2 native, không dùng iframe.
- **Quyết định:** Dùng `tauri::Window::add_child(WebviewBuilder, position, size)`.
- **Rủi ro đã xác minh (docs.rs, Tauri 2.12.6):**
  - Hàm chỉ khả dụng với feature `unstable`. Prototype bật feature này trong `Cargo.toml`.
  - Trên Windows, hàm có thể deadlock nếu gọi từ command đồng bộ hoặc event handler. Mọi command gọi `add_child` phải là `async`.
- **Hệ quả:** Có thể bị thay đổi ở bản Tauri sau. Trước M1 cần quyết định giữ hay thay thế.
- **Phương án thay thế:** Tách trình duyệt thành cửa sổ/tiến trình riêng, hoặc dùng API WebView không thuộc Tauri (wry trực tiếp).

## ADR-002: Một lệnh IPC duy nhất cho toàn bộ thao tác của toolbar

- **Trạng thái:** Chấp nhận (M1).
- **Bối cảnh:** Webview nội dung là trang web xa, không bao giờ được gọi IPC; chỉ toolbar tin cậy được gọi (capabilities/default.json). Số lượng thao tác trình duyệt sẽ tăng nhiều theo milestone.
- **Quyết định:** Toolbar gọi một lệnh `browser_command(action, args)` (action dạng chuỗi, args JSON). Backend kiểm tra action trong danh sách tường minh.
- **Lý do:** Giảm bề mặt capability, tránh trùng tên lệnh, dễ mở rộng ở M2–M5 mà không sửa capabilities.
- **Đánh đổi:** Mất type-check tự động giữa TS và Rust ở biên IPC — bù bằng cách định nghĩa payload trong `src/tabs.ts` và test Rust cho parsing action.

## ADR-003: Chặn mọi điều hướng phía trang; URL chỉ đổi qua toolbar

- **Trạng thái:** Chấp nhận (M1).
- **Bối cảnh:** Back/forward/history của tab phải là sự thật duy nhất giữa frontend và backend. WebView2 native child không có API back/forward phía Tauri.
- **Quyết định:** Mỗi webview nội dung đăng ký `on_navigation` trả `false` với mọi URL. Trang web không tự chuyển location, không bấm link ngoài. Mọi điều hướng đi qua toolbar → `Webview::navigate` (bỏ qua on_navigation). Lịch sử back/forward tự quản trong `BrowserState` (giới hạn 50 mục/tab).
- **Hạn chế đã biết:** Người dùng không click được link trong trang — đây là giới hạn tạm thời của M1, sẽ xử lý ở M4/M5 bằng cơ chế cho phép điều hướng cùng origin có kiểm soát. Ghi rõ trong docs/SECURITY.md khi hoàn thiện.

## ADR-004: Popup chặn cửa sổ mới, URL hợp lệ mở thành tab nền

- **Trạng thái:** Chấp nhận (M1), cập nhật 2026-11-18.
- **Bối cảnh:** `window.open`/target=_blank phải xử lý an toàn; không tạo cửa sổ lạ che toolbar. Bản đầu dùng cờ `allow_next` do toolbar bật khi người dùng giữ Ctrl, nhưng webview nội dung không có bridge và toolbar không thấy phím Ctrl của trang, nên tính năng chưa bao giờ chạy.
- **Quyết định:** `on_new_window` luôn trả `NewWindowResponse::Deny`. URL popup đi qua chính sách `page_navigation_allowed` (https, trừ danh sách chặn), rồi vào `PopupQueue` (tối đa 16 mục). Toolbar poll `popup_drain` và mở thành tab **nền** (không cướp focus, không tạo webview cho tới khi kích hoạt).
- **Lý do:** popup thường do người dùng bấm link nên mở tab nền là hành vi quen thuộc; giới hạn hàng đợi chặn trang spam; vẫn không có cửa sổ WebView2 lạ nào được tạo.
- **Hệ quả:** bỏ action `popup_allow` và state `AtomicBool`; `popup_drain` không còn tạo webview rỗng.

## ADR-005: rusqlite + bundled cho SQLite

- **Trạng thái:** Chấp nhận (M2).
- **Bối cảnh:** Spec yêu cầu SQLite cho bookmarks/history/preferences/session, có migrations, WAL, transaction, không block UI thread.
- **Quyết định:** `rusqlite` bản `bundled` (compile SQLite kèm app — không phụ thuộc runtime hệ thống), kết nối bọc `Arc<Mutex<Connection>>`, mở tại `app_data_dir/bytwina.db`, WAL + synchronous=NORMAL, bảng `schema_version` cho versioning. Lệnh DB chạy trong command async (luồng tokio), giữ khóa mutex ngắn.
- **Lý do chọn rusqlite thay vì sqlx/diesel:** đồng bộ, ít phụ thuộc, hợp máy dev 8 GB; sqlx async-heavy và diesel thiên về server SQL lớn.
- **Giới hạn:** Một connection duy nhất; nếu M6 đo thấy contention thì tách read pool.

## ADR-003: Điều hướng trong trang đang bị chặn (`deny_all`)

- **Trạng thái:** ĐÃ CHẤP NHẬN (2026-11-19), xem ADR-011.
- **Bối cảnh:** `on_navigation(deny_all)` trả về `false`, nên link trong trang và `target=_blank` không hoạt động. Chỉ thanh địa chỉ (IPC) được đổi URL.
- **Hệ quả:** Trình duyệt chưa thể duyệt web bình thường qua link. Nếu bỏ chặn, cần kiểm tra xem `on_navigation` có áp dụng cả cho `webview.navigate()` từ Rust hay không.
- **Phương án:** (a) cho phép http/https và áp dụng danh sách chặn; (b) giữ chặn và chỉ dùng thanh địa chỉ.

---
# Đề xuất cho M10–M15 (trạng thái: CHƯA CHẤP NHẬN, chưa có code)

## ADR-004 (đề xuất): M10 còn lại — giao diện và trải nghiệm
- Theme sáng/tối: toolbar đang dùng style inline với màu cố định. Cần chuyển sang biến CSS trước, rồi mới thêm theme. Ước lượng: một lượt, nhỏ.
- Split view, workspace, tab sleep, PiP: cần thay đổi bố cục Rust (nhiều webview cùng lúc, đo lại tài nguyên). Cần đo hiệu năng trước (xem docs/PERFORMANCE.md).
- Cử chỉ, quick actions, toolbar tùy biến: làm sau khi bố cục ổn định.
- **Quyết định cần bạn:** có làm theme trước không, và thứ tự còn lại.

## ADR-005 (đề xuất): M11 — Đồng bộ
- Không thể làm trong môi trường hiện tại: cần backend, xác thực, mã hóa đầu cuối và quản lý khóa. Đây là hạ tầng bạn chưa có.
- Phần làm được trước (không cần máy chủ): thiết kế định dạng dữ liệu đồng bộ, mô hình xung đột (last-write-wins hoặc CRDT), và xuất/nhập sao lưu cục bộ (Backup/Restore).
- **Quyết định cần bạn:** có chấp nhận làm sao lưu/khôi phục cục bộ trước không.

## ADR-006 (đề xuất): M12 — Hệ sinh thái mở rộng
- Rủi ro cao nhất trong roadmap. WebView2 không hỗ trợ đầy đủ tiện ích Chrome; cần kiểm chứng trên tài liệu chính thức trước khi thiết kế.
- Phần làm được: thiết kế API plugin nội bộ và mô hình quyền (permission manifest) mà không chạy mã bên thứ ba.
- Trước khi làm: cần ADR riêng về việc có giữ WebView2 hay chuyển sang engine khác.
- **Quyết định cần bạn:** có chấp nhận ràng buộc "chỉ WebView2" cho M12 không.

## ADR-007 (đề xuất): M13 — Đa nền tảng
- Không làm code trong giai đoạn này. Phần làm được: tách module platform-specific (hiện đã gọi `webview_version` và đường dẫn Windows) và viết tài liệu nghiên cứu Linux/macOS.
- Roadmap khuyến nghị Linux trước. Chưa có số liệu hay thử nghiệm nào.

## ADR-008 (đề xuất): M14 — Trợ lý thông minh (AI)
- Yêu cầu của roadmap: tùy chọn, không chạy nền, không gửi dữ liệu trang lên cloud mặc định.
- Không làm được khi chưa chọn mô hình (local hoặc cloud) và chính sách dữ liệu. Không tạo tính năng giả lập.
- **Quyết định cần bạn:** dùng mô hình nào (cloud có chủ đích hay local), và có chấp nhận AI là tính năng tùy chọn tắt mặc định không.

## ADR-009 (đề xuất): M15 — Bảo mật và riêng tư nâng cao
- Có thể làm một phần cục bộ: chặn theo danh sách mở rộng (cần filter list bảo trì, hiện chỉ có danh sách tối thiểu), chính sách HTTPS-first (cần xử lý điều hướng; liên quan ADR-003).
- Cần WebView2 API chưa kiểm chứng: chặn tài nguyên (WebResourceRequested), quản lý quyền site, DNS an toàn.
- Chống theo dõi vân tay (fingerprinting): cần chèn script vào trang, mâu thuẫn với nguyên tắc "không chèn JS đặc quyền". Cần quyết định riêng.
- Phát hiện lừa đảo: cần nguồn dữ liệu đáng tin cậy (dịch vụ bên ngoài) — hạ tầng.
- **Quyết định cần bạn:** có chấp nhận chèn script cho chống vân tay không, và nguồn danh sách chặn.

## ADR-006 (cập nhật): M12 — các phương án ngoài WebView2
- **Giữ WebView2 + API tiện ích riêng:** tiện ích của Bywina viết theo API nội bộ (quyền khai báo trước, không chạy mã bên thứ ba trong trang). Không tương thích tiện ích Chrome.
- **Chromium Embedded Framework (CEF):** là Chromium đầy đủ, có khả năng hỗ trợ tiện ích Chrome tốt hơn, nhưng RAM và kích thước lớn hơn nhiều và tích hợp Rust phức tạp.
- **Electron:** Chromium đầy đủ, nhưng nặng và trái với mục tiêu tài nguyên thấp trong spec.
- **Verso (Servo) qua Tauri:** thử nghiệm, chưa đủ chín cho trình duyệt đầy đủ.
- **WebView2 Extensions:** Microsoft có đặc tả thử nghiệm cho tiện ích trên WebView2 (github.com/MicrosoftEdge/WebView2Feedback). Cần kiểm chứng trên bản Runtime thật trước khi dùng.
- Nguồn tham khảo: https://github.com/MicrosoftEdge/WebView2Feedback/blob/main/specs/Extensions.md , https://v2.tauri.app/blog/tauri-verso-integration/ , https://blog.scottlogic.com/2023/02/01/webview2-electron-challengers-and-slightly-lighter-desktop-web-applications.html
- **Đề xuất:** giữ WebView2 + API nội bộ cho M12; chỉ xét CEF nếu yêu cầu tương thích tiện ích Chrome là bắt buộc.

## ADR-008 (cập nhật): M14 — trợ lý AI chỉ dùng cloud, bật tùy chọn
- Mặc định TẮT. Không chạy mô hình cục bộ (theo yêu cầu).
- Khi bật, người dùng nhập khóa API của nhà cung cấp. Nội dung trang chỉ gửi khi người dùng bấm "tóm tắt" hoặc "hỏi", không tự động.
- **Chưa làm** vì hai lý do:
  1. Lấy nội dung trang cần chèn script vào trang web từ xa. Nguyên tắc hiện tại cấm điều này (xem SECURITY.md). Cần ADR riêng về cách lấy nội dung (ví dụ: chỉ đọc khi người dùng cho phép theo từng trang).
  2. Khóa API không được lưu plaintext trong SQLite (spec). Cần thiết kế lưu trữ bằng Windows Credential Manager, phải được xem xét bảo mật trước.
- Đề xuất bước đầu: khóa API chỉ giữ trong bộ nhớ phiên (mất khi thoát), và chỉ gửi văn bản do người dùng dán vào.

## ADR-010 (đề xuất): Cập nhật tự động (self-update)
- Dùng `tauri-plugin-updater`. Bắt buộc có khóa ký (không tắt được).
- Các bước người dùng cần làm một lần: tạo cặp khóa (`npm run tauri signer generate`), đặt khóa công khai vào `tauri.conf.json`, đặt khóa bí mật vào GitHub Secret `TAURI_SIGNING_PRIVATE_KEY`.
- Nguồn cập nhật: `https://github.com/<chủ-repo>/releases/latest/download/latest.json` (dùng GitHub Releases, không cần máy chủ riêng).
- **Chưa kích hoạt** vì: đăng ký plugin khi chưa có khóa có thể làm app không khởi động. Sẽ kích hoạt sau khi có khóa công khai.

## ADR-011: Chấp nhận điều hướng trong trang theo HTTPS-first (thay cho `deny_all`)
- **Trạng thái:** Chấp nhận (2026-11-19). Thay thế ADR-003.
- **Quyết định:** cho phép điều hướng trong trang theo chính sách `page_navigation_allowed`:
  https (trừ danh sách chặn), localhost qua http, about:blank. Chặn http của trang khác và mọi giao thức khác.
  Nhập địa chỉ có `http://` được nâng cấp lên `https://` (trừ localhost).
- **Lý do:** không cho bấm link khiến trình duyệt không dùng được. Chính sách này giữ ranh giới: nội dung từ xa vẫn không có quyền IPC.
- **Hệ quả và rủi ro:**
  - Nhiều trang chỉ có http sẽ không mở được. Cập nhật 2026-11-23: ADR-018 thêm hộp thoại cho phép theo origin `http://host[:port]` thay cho chặn im lặng.
  - Chưa kiểm chứng: `on_navigation` có áp dụng cho `navigate()` từ Rust không. Nếu có, điều hướng do app khởi tạo vẫn đi qua chính sách này (các URL đó đều https/about:blank nên không bị chặn).
  - Chưa kiểm chứng trên Windows: bấm link, chuyển hướng (redirect) từ https sang http sẽ bị chặn.
- **Việc tiếp theo:** kiểm thử trên Windows với 20 trang thực tế. Cho phép http theo từng trang đã làm ở ADR-018 (hỏi theo origin, không theo từng URL).

## ADR-012: Phiên làm việc lưu trạng thái tab; chế độ riêng tư tạo lại webview

- **Trạng thái:** Chấp nhận (2026-11-18).
- **Bối cảnh:**
  - Phiên chỉ lưu `url` và `title`, nên khôi phục xong mất tab ghim và nhóm tab.
  - `incognito(true)` của Tauri chỉ có hiệu lực lúc tạo webview; bật chế độ riêng tư khi tab đang mở vẫn tiếp tục dùng cookie của profile thường.
- **Quyết định:**
  - Schema v2 thêm cột `pinned` và `group_name` vào `session_tabs`; DB bản cũ tự `ALTER TABLE` khi mở. Hai bảng M3/M10 (`downloads`, `reading_list`) vào cùng hệ thống migration.
  - `private_set` đóng mọi webview và tạo lại, tab nạp lại URL hiện hành với profile InPrivate (hoặc profile thường khi tắt).
- **Đánh đổi:** đổi chế độ riêng tư làm mất trạng thái tạm của trang (vị trí cuộn, form đang nhập). Chấp nhận vì đúng ngữ nghĩa riêng tư hơn là giữ trạng thái mà cookie vẫn dùng chung.
- **Giới hạn còn lại:** WebView2 vẫn dùng chung user data folder trên đĩa; chưa tách profile (xem [ROADMAP.md](ROADMAP.md)).

## ADR-013: Bảng nổi phủ toàn cửa sổ bằng cách nới webview toolbar

- **Trạng thái:** Chấp nhận (2026-11-18). Thay cách render bảng nổi cũ.
- **Bối cảnh:** Giao diện và mọi bảng (dấu trang, lịch sử, cài đặt…) nằm trong webview `toolbar` cao đúng `TOOLBAR_HEIGHT = 96`. Bảng đặt `position: absolute` bên trong bị cắt ở 96 px, gần như không dùng được. Webview con của Tauri xếp theo thứ tự tạo và không có API đổi z-order, nên không thể vẽ bảng đè lên webview nội dung.
- **Quyết định:**
  - Thêm cờ `PANEL_OPEN`; khi bật, `toolbar_height_for` trả về toàn bộ chiều cao cửa sổ, `layout` nới webview toolbar và ẩn mọi webview nội dung đã tạo.
  - Lệnh `panel_open` bật/tắt cờ này; đóng bảng thì `layout` trả toolbar về 96 px và gọi `focus_tab` để hiện lại tab đang hoạt động.
  - `focus_tab` giữ tab mới ở trạng thái ẩn khi `PANEL_OPEN` bật, tránh webview vừa tạo che bảng.
  - Frontend vẽ lớp phủ `.scrim` bắt đầu từ 96 px, nên hai hàng thanh công cụ vẫn bấm được (đổi bảng, đóng bảng).
- **Đánh đổi:** Trong lúc mở bảng, nội dung trang bị ẩn (không phải thu nhỏ) và không thể cuộn/đọc song song; đổi lại bảng có đủ chiều cao và hoạt động ổn định trên WebView2 mà không cần cửa sổ phụ.
- **Hướng thay thế sau này:** cửa sổ/webview riêng cho bảng, hoặc webview toolbar trong suốt phủ toàn cửa sổ nếu WebView2 cho phép hit-test theo vùng.

## ADR-014: Bảng màu lấy từ token Chrome, nhận diện thương hiệu theo Cốc Cốc

- **Trạng thái:** Chấp nhận (2026-11-19).
- **Bối cảnh:** Giao diện trước dùng bảng màu tự đặt (chàm→tím) nên trông như mockup. Chủ dự án yêu cầu tham khảo Chrome và Cốc Cốc.
- **Quyết định:**
  - `styles.css` đổi toàn bộ giá trị biến sang token Chrome đã xác minh từ mã nguồn Chromium (mixer màu + `TabStyle`): dải tab `#D3E3FD` / nền nhạt khi mất tiêu điểm `#E6E8EA`, tab đang chọn `#FFFFFF`, omnibox `#EDF2FA` → `#FFFFFF` khi gõ, vách ngăn `#A8C7FA`, chữ `#1F1F1F`/`#474747`, điểm nhấn `#0B57D0`, đỏ cảnh báo `#D93025`; chủ đề tối `#202124`/`#35363A`/`#A8C7FA`.
  - Hình tab theo Chrome: chỉ bo hai góc trên 10 px, cao 34 px, rộng 72–232 px, vách ngăn mảnh giữa tab không hoạt động, đang tải thì có thanh tiến độ ở đáy tab.
  - Cấu trúc giữ hai hàng nhưng chia 40 px + 56 px = `TOOLBAR_HEIGHT = 96` (không đổi hằng số Rust); dùng `box-shadow inset` thay `border-bottom` để 1 px viền không ăn vào phần chia sẵn.
  - Gom các tính năng phụ (lịch sử, danh sách đọc, tải xuống, từ điển, chế độ riêng tư, cài đặt) vào menu `⋮` như Chrome; trên dải tab chỉ còn "tìm tab" và `⋮`. `PanelKind` thêm `"menu"` và Panel nhận thêm `onOpen`.
  - Sao đánh dấu và "thêm vào danh sách đọc" đặt bên trong ô địa chỉ (vị trí của Chrome); trạng thái đã lưu đọc lại từ `bookmark_list`.
  - Nhận diện Cốc Cốc giữ ở hai chỗ: logo góc trái dải tab và màu xanh `#4FBA69` cho khóa HTTPS.
- **Đánh đổi:**
  - Menu `⋮` mở theo cơ chế ADR-013 (phủ toàn cửa sổ, tạm ẩn nội dung) vì webview con không đổi được z-order — khác Chrome là menu nổi đè lên trang.
  - Tab ghim 76 px phải ẩn tiêu đề và chấm nhóm tab, nếu không nút ghim/đóng tràn khỏi tab và mất vùng bấm.
  - Trạng thái "cửa sổ mất tiêu điểm" chỉ dựa vào sự kiện focus/blur của webview toolbar, chưa kiểm chứng trên máy thật; nếu sai thì dải tab chỉ giữ màu thường.
  - `preview.tsx` không còn dò nút theo `title` (các nút đã đổi chỗ) mà theo thuộc tính `data-panel`.
- **Chưa kiểm chứng:** Chưa chạy được trên Windows; màu và hình dạng chỉ đúng theo token đã đối chiếu, cần người dùng xem bản build thật.

## ADR-015: Chặn quảng cáo bằng adblock-rs + WebResourceRequested của WebView2

- **Trạng thái:** Chấp nhận một phần (2026-11-19). Bước chặn mạng đang làm; ẩn phần tử (cosmetic) để M4b.
- **Bối cảnh:** Yêu cầu chặn quảng cáo mức Cốc Cốc/Brave. Ràng buộc đã xác minh:
  - `WebviewBuilder::on_web_resource_request` của Tauri chỉ chạy cho protocol `tauri`, không áp dụng cho trang từ xa → không chặn bằng API Tauri.
  - `WebResourceRequested` của WebView2 **không có `Cancel()`**; cách từ chối là tự tạo response rỗng (`CreateWebResourceResponse` + `put_Response`).
  - `Fetch` không phải loại tài nguyên riêng (WebView2 gộp vào `XmlHttpRequest`); `WebSocket` không được đảm bảo chặn; `AddWebResourceRequestedFilter` bản 2 tham số bị lỗi với iframe nên phải dùng bản 3 tham số (source kinds).
  - `reqwest` chỉ là phụ thuộc của Tauri trên Android/Apple → Windows không có sẵn HTTP client.
- **Quyết định:**
  - Engine lọc: crate `adblock` 0.13.6 (MPL-2.0, Brave viết), `default-features = false` để bỏ `single-thread`; nếu giữ thì `Engine` là `!Send + !Sync` và không đặt vào state Tauri được.
  - Engine bất biến ⇒ mỗi lần cập nhật danh sách là dựng engine mới rồi hoán đổi `Arc`; đọc bằng `RwLock` vì callback chặn chạy trên luồng UI của cửa sổ.
  - Điểm chặn: COM `ICoreWebView2::add_WebResourceRequested` qua `Webview::with_webview`, cài cho từng webview tab trước điều hướng đầu tiên, không cài cho `toolbar`.
  - Danh sách: EasyList, EasyPrivacy, uBlock filters/privacy, ABPVN (tiếng Việt). Tải lúc chạy bằng `ureq` 3 (blocking → chạy ở luồng nền), cache `.txt` + engine đã serialize trong `app_data/filters/`. Không nhúng danh sách vào repo vì giấy phép GPL-3 và dung lượng.
  - Loại `document`/`main_frame`/`sub_frame`: WebView2 không phân biệt khung gốc với iframe, nên chỉ chặn khi đích và trang nguồn khác miền; nếu không thì bỏ qua. Đây là đánh đổi để không bao giờ làm trắng trang người dùng đang mở.
  - `Request::new(..., method)` truyền `"GET"` cố định ở bản này ⇒ các luật có `$method=post` chưa áp dụng.
- **Giới hạn đã biết (ghi rõ, không nói quá):**
  - Chưa có cosmetic filtering (ẩn phần tử), chưa có scriptlet/`$redirect` (cần `resource-assembler` + tài nguyên uBO), chưa chặn `websocket` tin cậy, `$popup` bị adblock-rs bỏ qua, chưa có `inline-script`.
  - Bộ đếm "đã chặn" là số request toàn phiên, chưa tách theo tab; chưa có per-site bật/tắt trên UI (mới có API).
  - Chưa kiểm chứng trên Windows: toàn bộ số liệu về hiệu năng và độ phủ chỉ là tài liệu của crate/WebView2, chưa đo trên máy thật.
- **Phương án đã loại:**
  - Extension MV3 (uBlock Origin Lite) trong WebView2: phải bật `AreBrowserExtensionsEnabled` từ trước khi tạo environment, phần mở rộng gắn với user data folder chứ không theo tab, Microsoft không tài liệu hóa `declarativeNetRequest` trong WebView2.
  - Chỉ dùng Tracking Prevention của Edge (`PreferredTrackingPreventionLevel`): chặn theo danh sách của Microsoft, không áp dụng được EasyList và không ẩn được phần tử.

## ADR-016: Tối ưu đường nóng bằng cách giảm việc, không thêm thư viện

- **Trạng thái:** Chấp nhận (2026-11-19). Chưa có số đo — xem docs/PERFORMANCE.md.
- **Bối cảnh:** Máy đích Pentium G7400 / 8 GB. Điểm nóng phía Rust là những hàm gọi rất dày:
  `layout()` chạy theo từng sự kiện resize, `hide_others()`/`apply_zoom()` theo mỗi lần chuyển tab,
  `should_block()` theo mỗi request mạng.
- **Phát hiện khi đọc code:** `BrowserState::snapshot()` clone URL + tiêu đề + `format!` nhãn cho mọi tab.
  Hàm này được gọi ở 9 chỗ nội bộ, trong đó 6 chỗ chỉ cần nhãn hoặc chỉ cần id.
- **Quyết định:**
  - Lưu `label` ngay khi tạo tab; thêm `created_labels()`, `tab_ids()`, `url_of()` để đường bố cục không dựng `StatePayload`.
    Các hàm này lấy danh sách rồi **thả khóa trước khi gọi WebView2**, vì callback của webview có thể quay lại cùng khóa này trên cùng luồng.
  - `layout()` tính kích thước vùng nội dung một lần; bỏ qua sự kiện resize có cùng hình học và cùng chế độ phủ (`LAST_LAYOUT`).
  - Vòng lặp nền (hiện 60 giây) chỉ gửi trạng thái khi thực sự có tab ngủ.
  - Bộ chặn: cờ `has_overrides` để bỏ hẳn việc soát tên miền khi người dùng chưa tắt chặn ở đâu; so sánh host bằng `eq_ignore_ascii_case` thay vì `to_ascii_lowercase` cấp phát mỗi request.
  - `strip = true` cho bản release.
- **Không làm (và lý do):**
  - Không thêm `arc-swap` cho `Engine`: khóa đọc `RwLock` không cạnh tranh rẻ hơn nhiều so với parse URL bên trong `check_network_request`; thêm dependency để tiết kiệm vài chục ns là không xứng.
  - Không tự viết bộ lọc tiền kiểm theo tên miền: adblock-rs đã đánh chỉ mục theo token của hostname; làm lại là trùng lặp.
  - Không bật `panic = "abort"`: chưa kiểm chứng tương tác unwind với callback COM.
  - `mimalloc` chỉ là feature `alloc-mimalloc`, mặc định tắt; chỉ bật khi `benchmarks.yml` cho thấy khác biệt.
- **Bằng chứng cần có trước khi nói "nhanh hơn":** số từ `cargo test --release -- --ignored --nocapture`
  và `scripts/bench.ps1` trên máy Windows thật.

### Vòng 2 — audit tầng DB/IPC (cùng ADR-016)

Subagent đọc `db.rs`/`commands.rs`/`browser.rs`/`main.rs` và đếm số lần chạm CSDL theo từng thao tác. Đã sửa:
- `Db` giữ bản sao toàn bộ bảng `settings` (`Arc<Mutex<HashMap>>`, nạp một lần lúc mở DB). `get_setting` không còn lấy khóa connection; `set_setting` ghi DB trước rồi cập nhật bộ nhớ nên cache không đi trước sự thật. Trước đó mỗi lượt điều hướng đọc 2-3 lần (`acceptedTermsVersion`, `searchEngine`, `zoom`).
- `terms::is_accepted` chỉ cache kết quả "đã chấp nhận" (AtomicBool). Không cache kết quả false để việc chấp nhận ở lần chạy sau vẫn đúng.
- `search_history` tách nhánh: ô tìm kiếm trống thì lấy `ORDER BY visited_at DESC LIMIT n` theo chỉ mục; chỉ dùng `LIKE '%x%'` (không index được) khi có từ khóa. Mở bảng Lịch sử trước đây luôn là một lần quét cả bảng.
- `record_history` không tạo bản trùng: nếu bản ghi mới nhất đã là URL này thì chỉ cập nhật tiêu đề. Đây là nguồn khiến bảng lịch sử phình và làm nặng chính truy vấn ở trên.
- `persist_session` so chữ ký phiên với lần ghi gần nhất và bỏ qua khi không đổi (vòng 30 giây trước đây luôn mở transaction `DELETE` + `INSERT` lại toàn bộ tab).
- Pragma `journal_mode=WAL` / `synchronous` không còn làm tắt cả CSDL khi thất bại (thư mục dữ liệu nằm trên ổ đồng bộ vẫn dùng được).

Chưa làm, cần số đo trước: rời việc nạp engine chặn quảng cáo khỏi lúc khởi động (hiện chạy nền ngay khi mở app, chiếm 1 nhân trên máy 2 nhân), và FTS5 thay `LIKE` cho tìm lịch sử.

## ADR-017: Bắt phím tắt bằng `AcceleratorKeyPressed` thay vì chỉ bằng script trong trang

- **Trạng thái:** Chấp nhận (2026-11-23). CHƯA compile, CHƯA chạy trên Windows.
- **Bối cảnh:** `SHORTCUT_FORWARD_JS` (browser.rs) bắt `keydown` trong trang rồi điều hướng
  tới host giả `shortcut.bytwina.invalid`; `on_navigation` chặn URL đó và chuyển payload cho
  toolbar qua `browser://key`. Đường này hoạt động nhưng có hai lỗ hổng không vá được từ
  JavaScript:
  - `editable()` cố ý bỏ qua hầu hết tổ hợp khi focus nằm trong `INPUT`/`TEXTAREA`
    (`Ctrl+L`, chữ số, `Tab`, `PageUp/Down`…), nếu không thì gõ chữ trong ô tìm kiếm của trang
    sẽ mở tab mới. Người dùng đang gõ trong trang là đúng lúc cần `Ctrl+L` nhất.
  - Trang không chạy được script của ta (CSP của trang chặn trước listener, khung `sandbox`,
    tài liệu chưa kịp đăng ký) thì không có phím tắt nào cả.
- **Kiểm chứng API (docs.rs webview2-com 0.39 / webview2-com-sys 0.39, windows 0.62):**
  - `ICoreWebView2Controller::add_AcceleratorKeyPressed` +
    `webview2_com::AcceleratorKeyPressedEventHandler::create(EventClosure<Option<ICoreWebView2Controller>,
    Option<ICoreWebView2AcceleratorKeyPressedEventArgs>>)`; event nằm trên **controller**, không
    phải `ICoreWebView2` như các hook khác trong dự án.
  - Args chỉ có `KeyEventKind`, `VirtualKey`, `KeyEventLParam`, `PhysicalKeyStatus`, `Handled`,
    `SetHandled(bool)` — **không** có trạng thái `Ctrl`/`Shift`, nên phải đọc `GetKeyState`
    (`Win32_UI_Input_KeyboardAndMouse`, đã thêm vào feature của crate `windows`).
- **Quyết định:**
  - Thêm `src/accelerators.rs` (thuần, có unit test) + `src/accelerators/webview2.rs` (COM),
    gắn trong `browser::ensure_webview` cùng chỗ với các hook khác.
  - Tập phím **trùng đúng** `SHORTCUT_FORWARD_JS`: `Ctrl`+`T W L D J H K R Q`, `Ctrl+Shift`+
    `N O F R T`, `Ctrl`+`1..9`/`Tab`/`PageUp`/`PageDown`/`=`/`-`/`/`, `F1 F5 F6 F11`,
    `Alt`+`←/→/Home`. Không thêm tổ hợp mới, để bật đường COM không đổi hành vi phím tắt.
  - `Ctrl+Alt` (= AltGr trên bàn phím quốc tế) bị bỏ qua hoàn toàn: đó là phím gõ chữ.
  - Đặt `Handled = TRUE` **là bắt buộc**: nếu không, `keydown` vẫn tới trang, `SHORTCUT_FORWARD_JS`
    chuyển lại đúng tổ hợp đó và một lần bấm `Ctrl+T` mở **hai** tab.
  - Payload giữ nguyên hình dạng `browser://key` ⇒ App.tsx không cần nhánh xử lý mới, chỉ phát
    lại thành `keydown` như trước. Chỉ `Ctrl+L`/`F6` cần thêm `cmd("toolbar_focus")` vì ô địa chỉ
    nằm trong webview toolbar (focus DOM một mình không nhận được bàn phím).
  - Không gọi `set_focus` trong callback COM: đang xử lý input mà đổi focus là re-entrancy, dễ
    deadlock theo ADR-001; việc chuyển focus đi qua lệnh IPC async.
- **Giới hạn đã biết:**
  - Chưa có UI đổi phím tắt; tập phím cố định.
  - `Ctrl+F/P/O/S/U` vẫn không đi qua đường này (đúng như trước): chúng chưa có trong
    `SHORTCUT_FORWARD_JS` nên vẫn do trang/WebView2 xử lý.
  - Toàn bộ là code mới: **chưa compile, chưa chạy**, chưa kiểm chứng hành vi thật của
    `GetKeyState` trong `AcceleratorKeyPressed` trên máy Windows.
- **Phương án đã loại:**
  - Chỉ mở rộng `SHORTCUT_FORWARD_JS` (bỏ `editable()`): cướp phím gõ chữ của trang, và vẫn
    không cứu được trường hợp trang chặn script.
  - Dùng `AddScriptToExecuteOnDocumentCreated` để bắt ở `document_start` rồi `postMessage`: vẫn
    là JavaScript trong trang, trang vẫn chặn được.

## ADR-018: Trang lỗi điều hướng + hộp thoại cho phép HTTP theo origin

- **Trạng thái:** Chấp nhận (2026-11-23). CHƯA compile, CHƯA chạy trên Windows.
- **Bối cảnh:** hai lỗ hổng UX của chính sách hiện tại.
  - `page_navigation_allowed` chặn thẳng mọi `http://` ngoài localhost. Router, NAS, máy in,
    trang quản trị nội bộ dùng `http://192.168.x.x` nên tab **không đổi gì**, người dùng tưởng
    trình duyệt treo hoặc hỏng mạng. HTTPS-first là đúng, nhưng chặn im lặng thì không giải
    thích được gì và không có đường vòng nào.
  - Khi điều hướng thất bại (sai tên miền, mất mạng, chứng chỉ hỏng), WebView2 **giữ nguyên
    tài liệu đang hiển thị**. Bấm một liên kết hỏng mà màn hình không đổi; không tín hiệu,
    không nút thử lại, còn ô địa chỉ thì đã hiện URL mới — càng khó hiểu.
- **Kiểm chứng API** (docs.rs webview2-com 0.39 / webview2-com-sys 0.39):
  - `ICoreWebView2::add_NavigationCompleted` + `NavigationCompletedEventHandler::create(
    EventClosure<Option<ICoreWebView2>, Option<ICoreWebView2NavigationCompletedEventArgs>>)`;
    cùng loại hook `cosmetic/webview2.rs` đang dùng, khác token nên không giành event của nhau.
  - Args có `IsSuccess(*mut BOOL)`, `WebErrorStatus(*mut COREWEBVIEW2_WEB_ERROR_STATUS)`,
    `NavigationId`. `COREWEBVIEW2_WEB_ERROR_STATUS` bọc `i32` (truy cập `.0`), so sánh với các
    hằng `COREWEBVIEW2_WEB_ERROR_STATUS_*` (đã kiểm từng tên trên docs.rs).
  - `ICoreWebView2::Source(*mut PWSTR)` + `webview2_com::take_pwstr`, đúng đường
    `permissions/webview2.rs` đọc URI.
- **Quyết định:**
  - `src/errors.rs` thuần (có unit test): `should_report`, `escape_html`, `page_html`;
    `src/errors/webview2.rs` giữ phần COM. Gắn trong `browser::ensure_webview`, cạnh các hook cũ.
  - Trang lỗi hiện bằng cách gán `document.documentElement.innerHTML` qua `webview.eval`,
    **không** dùng `NavigateToString`: cách đó thêm một mục lịch sử cho nội dung sinh ra (Back
    phải bấm hai lần) và chạy qua `on_navigation`/`on_page_load` như một lần tải thật, tức là
    ghi rác vào lịch sử duyệt web. Ghi đè DOM thì không sinh mục lịch sử nào.
  - Bỏ qua `about:blank`, URL rỗng và `OPERATION_CANCELED` (đổi tab, đóng tab, bấm liên kết
    khác trong lúc tải) để không báo lỗi cho những lần chính ta huỷ.
  - Nút "Thử lại" là liên kết `<a href>` tuyệt đối tới URL gốc, nên đi qua `on_navigation`
    như mọi liên kết khác và chính sách HTTPS-first vẫn áp dụng.
  - HTTP: `navigation::HttpGuard` (`RwLock<HashSet<origin>>` + `Mutex<Option<PendingHttp>>`)
    giữ trong bộ nhớ vì `on_navigation` chạy trên luồng UI. Chưa cho phép thì trả `false`
    (vẫn chặn) và báo `browser://http` `{origin, url}` cho toolbar; người dùng trả lời qua lệnh
    `http_answer`; chọn "nhớ" thì lưu `settings.httpAllowedOrigins` (mảng JSON) và nạp lại
    lúc khởi động. Hỏi **theo origin** `http://host[:port]`, không theo từng URL.
  - Trả lời xong, backend tự `navigate_to` lại đúng tab + URL đang chờ; frontend không tự điều
    hướng để không mở nhầm tab khi người dùng đã đổi tab trong lúc trả lời.
  - Hộp thoại là modal chặn đường ở giữa cửa sổ (`HttpPrompt.tsx`, z-index 130, trên mọi bảng
    khác) vì trang chưa mở được; thẻ hỏi quyền vẫn nằm trong bong bóng thông tin trang.
  - Mặc định **không** nhớ: HTTP nội bộ thường không mã hoá, không nên tự cho phép lần sau.
  - Danh sách đã lưu chỉ nhận origin http hợp lệ (`http_needs_permission`), nên một tệp cài
    đặt bị sửa tay cũng không nới được HTTPS.
- **Giới hạn đã biết:**
  - Trang lỗi thay DOM của trang đang hiển thị: script của trang cũ có thể lỗi sau đó (chấp
    nhận — tab đó đã hỏng). CSP `style-src` của trang cũ có thể chặn khối `<style>`: chữ vẫn
    đọc được nhưng mất bố cục.
  - Chỉ áp dụng cho tài liệu chính của webview tab; iframe lỗi không có trang riêng.
  - Chưa có nút xoá origin đã cho phép trong Cài đặt (hiện chỉ sửa được qua khoá
    `httpAllowedOrigins` trong CSDL).
  - Toàn bộ là code mới: **chưa compile, chưa chạy**, chưa kiểm chứng hành vi thật của
    `NavigationCompleted`/`NavigationCompletedEventArgs` trên máy Windows.
- **Phương án đã loại:**
  - `NavigateToString` cho trang lỗi: rác lịch sử và chạy lại `on_navigation`.
  - Mở thẳng `http://` khi người dùng gõ tay vào ô địa chỉ: dán liên kết từ email cũng là gõ
    tay, không phân biệt được nguồn.
  - Hỏi theo từng URL: router/NAS đổi URL liên tục sẽ hỏi mãi.