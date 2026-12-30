# Roadmap phát triển Bytwina Browser

Chủ dự án chốt hướng đi: **ổn định, an toàn, đủ dùng hằng ngày trước; tính năng mới sau**.
Các mốc M0–M15 cũ đã bỏ; những gì đã xong nằm trong [CHANGELOG.md](CHANGELOG.md).

Quy ước trạng thái:
- `[x]` đã chạy thật và có bằng chứng trong repo/CI.
- `[ ]` **chưa hoàn thành**: có thể đã có code hoặc unit test nhưng chưa smoke test runtime
  trên Windows thì vẫn để mở.
- Không merge tính năng mới liên quan WebView2/CSP nếu chưa có smoke test chạy thật trên
  Windows (xem [TESTING.md](TESTING.md)).

Trạng thái chung: CI là nguồn xác nhận bắt buộc cho biên dịch/test tĩnh; kiểm thử thủ công
trên Windows vẫn còn mở.

## P0 — Reliability (ưu tiên cao nhất)
Mục tiêu: không crash, không mất dữ liệu, không lỗi điều hướng.

- [ ] Kiểm tra toàn bộ luồng mở/đóng tab, chuyển tab, khôi phục tab (đã có unit test
  `browser.rs`; cần smoke test thật bằng WebView2).
- [ ] Xử lý crash và treo WebView2 (chưa có cơ chế phát hiện/khôi phục webview treo).
- [ ] Kiểm tra back/forward, reload, redirect, download (đã có code + test logic; chưa kiểm
  tra trên trang thật).
- [ ] Kiểm tra khôi phục session sau khi tắt đột ngột (đã có lưu phiên mỗi 60 giây + test DB;
  chưa thử kill tiến trình thật).
- [ ] Kiểm tra memory leak khi mở nhiều tab (cần chạy `scripts/bench.ps1` và mở 10 tab thật).
- [ ] Xử lý lỗi mạng, timeout và chứng chỉ HTTPS (đã có trang lỗi cơ bản; chưa kiểm tra
  timeout/chứng chỉ thật).
- [ ] Chạy checklist Windows trong [TESTING.md](TESTING.md) và ghi kết quả + phiên bản WebView2.
- [ ] Cập nhật tài liệu sau mỗi lần kiểm chứng; không đánh dấu xong khi chưa chạy.

## P1 — Security & Privacy (ưu tiên rất cao)
- [ ] Audit toàn bộ IPC giữa Rust và WebView.
- [ ] Kiểm tra quyền truy cập filesystem, shell và native APIs.
- [ ] Kiểm tra extension bridge và content script.
- [ ] Hoàn thiện cookie isolation và InPrivate (hiện chưa cô lập cookie; xem
  [SECURITY.md](SECURITY.md)).
- [ ] Kiểm tra password vault, cơ chế khóa và xóa dữ liệu (cooldown hiện chỉ trong RAM).
- [ ] Đánh giá bảo vệ chống tracking và fingerprinting.
- [ ] Kiểm tra updater, chữ ký bản cập nhật và nguồn tải (hiện thiếu khóa ký/secret).

## P2 — Browser Core (ưu tiên cao)
- [ ] Hoàn thiện bookmark, history và download manager (đã có nền + test; cần kiểm tra UI
  và luồng thật).
- [ ] Hoàn thiện tab groups, pinned tabs và split view (đã có code + test logic).
- [ ] Hoàn thiện session restore và backup/restore (tự sao lưu định kỳ đã có code + test).
- [ ] Cải thiện adblock: network filtering, cosmetic filtering, rule compatibility
  (luật chung mới chạy trên domain rủi ro cao; 8 scriptlet thủ công ở document-start chưa
  chạy thử thật).
- [ ] Kiểm tra tương thích website và Web APIs (chưa có bộ trang kiểm thử).
- [ ] Kiểm tra hoạt động với nhiều profile người dùng (chưa có; cũng còn việc chọn profile
  mặc định khi tạo workspace mới).
- [ ] Kiểm tra toàn vẹn tệp tải về (checksum) — cần biết trước giá trị kỳ vọng.
- [ ] Kiểm thử thủ công Reader mode (`ReaderView.tsx` + `reader_extract` đã có code, chưa
  xác nhận runtime).
- [ ] Kiểm thử thủ công trình xem PDF cục bộ (`PdfView.tsx` dùng pdf.js dưới CSP, chưa xác
  nhận worker/WASM trên Windows).

## P3 — User Experience
- [ ] Thiết kế lại các trạng thái loading, error, empty và permission.
- [ ] Hoàn thiện giao diện Settings.
- [ ] Thêm tùy chỉnh phím tắt.
- [ ] Hoàn thiện giao diện quản lý tab (tham khảo Zen/Vivaldi: tab dọc, compact, split view).
- [ ] Cải thiện accessibility.
- [ ] Thêm giao diện onboarding lần đầu (đã có `Onboarding.tsx`; cần kiểm tra thực tế và
  cập nhật theo hướng Fluent 2).

## P4 — Advanced Features
- [ ] Extension support hoàn chỉnh hơn (hiện là bản thử nghiệm opt-in, không tương thích
  Chrome Web Store/Firefox; chỉ mở rộng sau khi P0/P1 xong).
- [ ] Browser profiles.
- [ ] Workspace.
- [ ] Sync dữ liệu giữa thiết bị.
- [ ] Web app / PWA integration.
- [ ] Container hoặc profile isolation.
- [ ] Tùy chỉnh search engine.

## P5 — Release & Distribution
- [ ] Hoàn thiện Windows installer.
- [ ] Code signing và SmartScreen reputation.
- [ ] Kiểm tra auto-update (cần khóa ký và 3 secret; xem [RELEASE.md](RELEASE.md)).
- [ ] Thiết lập crash reporting có sự đồng ý của người dùng.
- [ ] Kiểm tra clean install, upgrade và uninstall — bản đề xuất ban đầu đánh dấu `[x]`
  nhưng repo chưa có biên bản kiểm thử và [TESTING.md](TESTING.md) vẫn để mở; cần chạy lại
  và ghi kết quả trước khi đánh dấu xong.
- [ ] Tạo bộ regression tests trước mỗi release.
- [ ] Bổ sung ảnh chụp cửa sổ thật trên Windows 11 cho README/docs.

## Hiệu năng (thuộc P0, không tối ưu theo cảm giác)
- [ ] Đo cold/warm startup, RAM rảnh, 1/5/10 tab, chuyển tab, CPU nền bằng
  `scripts/bench.ps1` và công cụ bổ sung.
- [ ] Chỉnh ngưỡng tab ngủ và chính sách giữ trạng thái theo số đo thật.

## Không làm ở giai đoạn này
- Không tự viết browser engine riêng.
- Không chuyển toàn bộ WebView2 sang Servo.
- Không thêm AI assistant, VPN hoặc đồng bộ cloud khi phần lõi chưa ổn định.
- Không tuyên bố hỗ trợ extension đầy đủ nếu chưa tương thích API thực tế.
- Không tối ưu hiệu năng dựa trên cảm giác; phải benchmark trước và sau.

## Tham chiếu khi làm sau P0/P1
- **Vivaldi**: tổ chức tab, workspace, split view, tùy biến.
- **Brave**: thiết kế tracking protection, chặn quảng cáo, kiểm soát quyền riêng tư.
- **Zen Browser**: bố cục tab dọc, compact mode, trải nghiệm làm việc.
- **Firefox**: kiến trúc bảo mật, quyền truy cập, hệ thống extension.
- **Fluent 2**: token màu surface/layer, bo góc, spacing, elevation, dark/light cho UI Windows.

## Tiêu chí đủ trưởng thành
| Hạng mục | Tiêu chí hoàn thành |
|---|---|
| Reliability | Không còn lỗi nghiêm trọng trong luồng sử dụng chính |
| Security | Không còn lỗ hổng nghiêm trọng chưa xử lý |
| Privacy | InPrivate và dữ liệu người dùng hoạt động đúng |
| Performance | Có benchmark RAM, CPU, startup, tab switching |
| Compatibility | Kiểm thử trên nhiều website phổ biến |
| Testing | Có automated regression tests |
| Release | Installer, updater và uninstall đáng tin cậy |
