import { useState } from "react";
import { cmd } from "./tabs";
import { t } from "./i18n";
import { AlertIcon } from "./Icons";

export interface HttpAsk {
  origin: string;
  url: string;
}

/// Hộp thoại cho phép một địa chỉ HTTP không mã hoá (ADR-018).
///
/// Đặt giữa màn hình, không nằm trong bong bóng thông tin trang như thẻ hỏi
/// quyền: đây là câu hỏi chặn đường — trang không mở được cho tới khi trả lời,
/// nên phải ở chỗ không thể bỏ sót.
export default function HttpPrompt({ ask, onDone }: { ask: HttpAsk; onDone: () => void }) {
  const [remember, setRemember] = useState(false);

  const answer = (allow: boolean) => {
    void cmd("http_answer", {
      allow: allow ? "1" : "0",
      remember: remember ? "1" : "0",
    }).catch(() => undefined);
    onDone();
  };

  return (
    <div className="http-backdrop">
      <section className="http-card" role="dialog" aria-modal="true" aria-label={t("http.title")}>
        <h2 className="http-title">{t("http.title")}</h2>
        <p className="http-origin">{ask.origin}</p>
        <p className="http-url">{ask.url}</p>
        <p className="http-body">
  <AlertIcon />
  <span>{t("http.body")}</span>
 </p>
        <label className="http-remember">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
          />
          {t("http.remember")}
        </label>
        <div className="http-buttons">
          <button type="button" className="btn" onClick={() => answer(false)}>
            {t("http.block")}
          </button>
          <button type="button" className="btn primary" onClick={() => answer(true)}>
            {t("http.allow")}
          </button>
        </div>
      </section>
    </div>
  );
}
