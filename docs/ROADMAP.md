# Việc còn lại

Kế hoạch chia mốc M0–M15 đã bỏ theo yêu cầu của chủ dự án; tệp này chỉ liệt kê việc còn
mở. Những gì đã xong nằm trong [CHANGELOG.md](CHANGELOG.md).

Trạng thái chung: CI là nguồn xác nhận bắt buộc cho biên dịch/test; **kiểm thử thủ công trên
Windows vẫn còn mở**. Tính năng WebView2/CSP chỉ được coi là xong khi có smoke test thật và
kết quả được ghi lại.

## Trước tiên
- [ ] Đưa cây hiện tại qua CI (`frontend`, `rust`, `version`) và sửa lỗi đầu tiên nó báo.
- [ ] Chạy checklist Windows trong [TESTING.md](TESTING.md) trên máy thật, ghi lại kết quả.
- [ ] Không merge tính năng mới liên quan WebView2/CSP nếu chưa có smoke test chạy thật trên Windows.

## Dữ liệu
- [x] Tự sao lưu CSDL định kỳ (khởi động cũ hơn 24h → tạo bản mới, giữ 5 bản tự động; công tắc trong Cài đặt).
- [ ] Chọn profile mặc định khi tạo workspace mới.

## Tải xuống
- [ ] Kiểm tra toàn vẹn tệp tải về (checksum) — cần biết trước giá trị kỳ vọng.
- [x] Tiếp tục tải sau khi mất mạng: `CanResume`/`Resume` của WebView2, nút "Tiếp tục" trong bảng tải xuống
  (chưa chạy thử trên máy thật).

## Chặn quảng cáo
- [x] Luật ẩn phần tử chung đã chạy, giới hạn theo danh sách domain rủi ro cao (`is_high_risk`);
  mở rộng cho diện rộng cần đo trước để tránh ẩn nhầm.
- [x] Scriptlet (`##+js(...)`): bộ viết tay 8 scriptlet phổ biến (`cosmetic/scriptlets/`), chèn ở
  document-start qua `NavigationStarting` + `AddScriptToExecuteOnDocumentCreated` (chưa chạy thử
  trên máy thật); lần chèn sau `NavigationCompleted` giữ làm dự phòng. Bộ đếm theo từng tab đã có.

## Trình duyệt
- [ ] Kiểm thử thủ công Reader mode trên trang thật: đã có `ReaderView.tsx` (trích nội dung,
  phông/nền, đọc to bằng giọng Windows) và `reader_extract`, nhưng chưa xác nhận runtime.
- [ ] Kiểm thử thủ công trình xem PDF cục bộ: đã có `PdfView.tsx` dùng pdf.js dưới CSP
  `worker-src 'self' blob:` / `'wasm-unsafe-eval'`, nhưng chưa xác nhận worker/WASM trên Windows.

## Hiệu năng
- [ ] Số đo thật trên Windows: cold/warm startup, RAM rảnh, 1/5/10 tab, chuyển tab, CPU nền
  (`scripts/bench.ps1`).
- [ ] Chỉnh ngưỡng tab ngủ và chính sách giữ trạng thái theo số đo đó.

## Phát hành
- [ ] Ký số bộ cài (hiện SmartScreen cảnh báo) và đặt 3 secret cho tự cập nhật
  (xem [RELEASE.md](RELEASE.md)).
- [ ] Ảnh chụp màn hình thật cho README và docs (đang là chỗ trống).
