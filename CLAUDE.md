# CLAUDE.md — Quy tắc cho Bytwina Browser

- Ngôn ngữ trao đổi với chủ dự án: tiếng Việt, ngắn gọn.
- Phạm vi: trình duyệt desktop Windows (Tauri 2 + WebView2 native). Danh sách việc còn mở ở docs/ROADMAP.md; không mở hạng mục mới khi chủ dự án chưa yêu cầu.
- Không tuyên bố test/build đã pass nếu chưa chạy thật. Ghi rõ lệnh đã chạy và kết quả. Code mới viết là CHƯA compile, CHƯA test runtime.
- Không dùng iframe thay cho WebView2 native.
- Không push code, tạo release, hay commit secret khi chưa được phép.
- Không kiểm chứng API bằng trí nhớ: xác minh trên tài liệu chính thức trước.
- Nếu môi trường không có crates.io/npm, ghi rõ "chưa compile" thay vì giả định.
