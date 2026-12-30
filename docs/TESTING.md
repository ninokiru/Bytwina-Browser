# Kiểm thử

## Tự động (đã chạy trên CI, Windows; xem lần chạy gần nhất của `ci.yml`)
- `apps/desktop/src-tauri/src/db.rs` (module `tests`): bookmark, lịch sử, cài đặt, phiên (kèm ghim/nhóm), tải xuống, danh sách đọc, nâng cấp schema v1 → v2.
- `navigation.rs`: chuẩn hóa địa chỉ (kể cả `host:port`, localhost), chặn giao thức nguy hiểm, chính sách HTTPS-first, danh sách chặn popup, `HttpGuard` (origin http `host[:port]`, hỏi một lần cho mỗi origin, danh sách đã lưu dạng JSON sắp xếp).
- `errors.rs`: `should_report` (bỏ qua `about:blank`, URL rỗng, lần tải bị huỷ), `escape_html`, `page_html` (không sinh thẻ `<html>`).
- `browser.rs`: tab, ghim, riêng tư, lịch sử back/forward, giới hạn lịch sử, tên file tải xuống.
- `downloads.rs`: cấp id tăng dần, bỏ qua tổng byte ≤ 0, chốt bản ghi khi xong.
- `filters.rs`: chặn request theo cú pháp ABP, ngoại lệ `@@`, tắt theo trang, danh sách bị tắt (engine bỏ qua nhưng vẫn liệt kê), `custom.txt` không tắt được, cache engine cũ bị bỏ.
- `cosmetic.rs`: CSS thẩm mỹ theo tên miền, `$generichide`, ngoại lệ `#@#`, mỗi luật một khối;
  `cosmetic/scriptlets/mod.rs`: bộ scriptlet có thật trong engine (kể cả nhánh cache), tên/alias
  không trùng, nội dung base64 bắt đầu bằng `function`, không chạm API ứng dụng, mã chống chạy lặp;
  `cosmetic/webview2.rs`: script đọc class/id, script trả trang, ghép CSS + scriptlet một lượt.
- `backup.rs`: tên tệp không hợp lệ, tạo/liệt kê/xoá bản lưu, khôi phục áp dụng ở lần mở CSDL sau, marker chỉ dùng một lần, tự động: lượt đầu tạo, dưới 24h không tạo, quá hạn mức chỉ xóa bản tự động còn đúng 5 bản.
- Chạy: `cargo test --all-targets` trong `apps/desktop/src-tauri` (CI đã có bước này).

**Trạng thái:** xem lần chạy gần nhất của `ci.yml`; kiểm thử thủ công trên Windows vẫn chưa thực hiện.

## Thủ công trên Windows (chưa thực hiện)
Đánh dấu [x] khi làm xong và ghi kết quả + phiên bản WebView2.

- [ ] Mở app, 2 tab, chuyển tab, đóng tab, đóng tab cuối (tự mở tab mới).
- [ ] Gõ địa chỉ có/không có `https://`, từ khóa tìm kiếm, `javascript:` (phải bị từ chối).
- [ ] Đổi kích thước cửa sổ: toolbar không bị đè, tab nội dung khớp.
- [ ] Đổi DPI (125%, 150%): nội dung không lệch.
- [ ] Trang lỗi: gõ tên miền sai → tab hiện trang lỗi kèm URL + "Thử lại"; bấm Thử lại sau khi mạng trở lại thì trang mở đúng. Đổi tab sang trang khác phải không hiện trang lỗi.
- [ ] HTTP: mở một địa chỉ `http://` ngoài localhost (router/NAS) → hộp thoại hiện đúng origin; "Không mở" thì tab đứng yên, "Vẫn mở" thì trang mở; tick nhớ rồi khởi động lại app → lần sau không hỏi.
- [ ] Phím tắt khi tiêu điểm trong trang: Ctrl+T, Ctrl+W, Ctrl+L, Ctrl+R vẫn chạy (không bị trang nuốt).
- [ ] Ctrl+Shift+T: đóng 2 tab rồi mở lại → tab quay lại đúng URL và đúng tiêu đề cũ, mới nhất trước; chế độ riêng tư không nhớ tab của phiên thường.
- [ ] Chuyển động: tab mới hiện dần; bảng ⋮ trượt vào khi mở và thu về góc khi đóng; chip nhắc quyền trượt vào; bật Giảm chuyển động trong Cài đặt thì các hiệu ứng này tắt.
- [ ] Cài đặt → Chặn quảng cáo: tắt danh sách abpvn rồi mở lại một trang báo Việt có quảng cáo → thấy khác so với lúc bật; bật lại; khởi động lại app vẫn giữ lựa chọn.
- [ ] Đang mở trang bị ẩn phần tử quảng cáo, tắt công tắc chặn (hoặc tắt chặn cho trang đó trong bảng khiên): phần tử hiện lại ngay, không cần tải lại.
- [ ] Scriptlet: mở một trang có luật `##+js(...)` (ví dụ báo Việt có `set-constant`/`prevent-fetch`), DevTools → Console gõ `window.__bytwina_scriptlets__` phải ra một số; F5 lại trang vẫn đúng một lượt chạy, không chồng chất; tắt chặn rồi áp lại thì không chạy thêm.
- [ ] "Mở thư mục danh sách" mở đúng thư mục chứa các .txt; bấm "Cập nhật danh sách" thì mốc "Cập nhật lần cuối" đổi và khởi động lại app không tải lại ngay.
- [ ] Mở 10 tab trong 1 giờ: không crash, RAM không tăng liên tục.
- [ ] Tải một file (PDF, ZIP): có trong panel ⤓, file nằm trong Downloads, không ghi đè file cũ.
- [ ] Tải file lớn: bảng Tải xuống hiện thanh tiến độ + số byte tăng dần; bấm Huỷ thì dừng và mục đó không còn ở danh sách đang chạy.
- [ ] Tiếp tục tải sau khi mất mạng: tải tệp lớn → ngắt mạng giữa chừng → nối mạng lại → nút "Tiếp tục" hiện → bấm thì tệp hoàn tất, kích thước/đuôi tệp đúng.
- [ ] Mục đã tải xong: "Mở tệp" mở đúng tệp, "Thư mục" mở Explorer đúng thư mục.
- [ ] Reader Mode (Ctrl+Shift+R): trích đúng nội dung bài viết, đổi phông/nền được, không làm mất toolbar; đọc to bằng giọng Windows hoạt động và dừng được.
- [ ] Xem PDF cục bộ (Ctrl+O): mở PDF qua pdf.js, chuyển trang/zoom/xoay được, chọn/copy chữ được; Console không có lỗi CSP worker/WASM.
- [ ] Cài đặt → HTTP: origin đã cho phép hiện trong danh sách; bấm Gỡ thì lần vào lại origin đó bị hỏi lại; khởi động lại app vẫn đúng.
- [ ] Cài đặt → Sao lưu: tạo bản lưu, "Mở thư mục" mở đúng thư mục; khôi phục rồi khởi động lại thì dữ liệu là bản đã chọn; xoá bản lưu thì mất khỏi danh sách.
- [ ] Tự sao lưu: xoá thư mục backups (hoặc bỏ "backupAuto" trong settings), khởi động lại app → có bản `bytwina-auto-*` mới; khởi động lại ngay lần nữa thì KHÔNG tạo thêm (dưới 24h); tắt công tắc "Tự sao lưu mỗi ngày" rồi khởi động lại → không tạo bản tự động; bản tạo tay không bị tự xoá khi vượt 5 bản tự động.
- [ ] Lịch sử và dấu trang: thêm, tìm, xóa.
- [ ] Chế độ 🕶: trang mới không vào lịch sử.
- [ ] Xóa dữ liệu duyệt web: lịch sử, tải xuống, phiên đều trống.
- [ ] Đóng app bất thường (kết thúc tiến trình): mở lại, tab được khôi phục (tối đa 60 giây mất).
- [ ] Thiếu WebView2 Runtime: `bytwina.log` có dòng lỗi rõ ràng.
- [ ] Cài đặt, gỡ cài đặt NSIS: không để lại lỗi; dữ liệu người dùng có/không bị xóa (ghi rõ).
- [ ] Nâng cấp từ bản cũ sang bản mới: CSDL được giữ nguyên.
- [ ] Profile: hai cửa sổ không dùng chung lịch sử riêng tư (hiện CHƯA cô lập cookie; xem SECURITY.md).

## Chưa có
- Kiểm thử nhiều website thật (cần danh sách và quy trình); kiểm thử hồi quy tự động cho UI.
