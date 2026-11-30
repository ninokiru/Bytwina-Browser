import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // preview.html là trang dựng giao diện thật cho ảnh chụp tài liệu
  // (scripts/capture-screens.mjs). Thiếu nó trong input thì `vite build` chỉ
  // sinh index.html và `vite preview` trả index.html cho /preview.html — ứng
  // dụng chạy không có mock IPC nên ảnh chụp ra màn hình Điều khoản cho mọi
  // mục. Đây là lý do docs/screenshots trước đây toàn một ảnh giống nhau.
  build: {
    // WebView2 trên Windows luôn là Chromium mới; nhắm thẳng vào đó để chunk
    // dùng chung giữa index.html và preview.html được phép dùng cú pháp hiện đại
    // (top-level await) thay vì lỗi "Top-level await is not available".
    target: "chrome120",
    rollupOptions: {
      input: { main: "index.html", preview: "preview.html" },
    },
  },
});
