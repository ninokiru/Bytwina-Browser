import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import SoloPanel from "./SoloPanel";
import type { PanelKind } from "./Panel";
import "./styles.css";
// Sau styles.css để các luật thiết kế bổ sung thắng khi cùng độ ưu tiên.
import "./design.css";
import "./solo.css";

// Bảng nổi là webview riêng (xem apps/desktop/src-tauri/src/browser.rs), nạp
// cùng index.html này nhưng chỉ vẽ đúng một bảng: Rust đặt loại bảng vào
// window.__BYTWINA_SOLO bằng init script trước khi trang chạy.
const solo = (window as unknown as { __BYTWINA_SOLO?: string }).__BYTWINA_SOLO;

if (solo) document.documentElement.classList.add("solo");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {solo ? <SoloPanel kind={solo as PanelKind} /> : <App />}
  </React.StrictMode>,
);
