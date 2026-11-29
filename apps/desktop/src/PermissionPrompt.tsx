import { useState } from "react";
import { cmd } from "./tabs";
import { t, type Key } from "./i18n";

export type PermissionKind = "camera" | "microphone" | "geolocation" | "notifications" | "clipboard";

export interface PermissionPrompt {
  id: number;
  origin: string;
  kind: PermissionKind;
}

// Tra tường minh thay vì nội suy chuỗi: `t` nhận đúng khóa đã khai báo.
const KIND_KEYS: Record<PermissionKind, Key> = {
  camera: "perm.kind.camera",
  microphone: "perm.kind.microphone",
  geolocation: "perm.kind.geolocation",
  notifications: "perm.kind.notifications",
  clipboard: "perm.kind.clipboard",
};

/// Thẻ hỏi quyền, đặt trong bong bóng thông tin trang (cùng chỗ với bộ chặn
/// quảng cáo) giống Chrome/Cốc Cốc, thay vì một hộp nổi riêng ở góc màn hình.
export default function PermissionPrompt({
  prompt,
  onDone,
}: {
  prompt: PermissionPrompt;
  onDone: () => void;
}) {
  const [remember, setRemember] = useState(true);

  const answer = (allow: boolean) => {
    void cmd("permission_respond", {
      id: String(prompt.id),
      allow: allow ? "1" : "0",
      remember: remember ? "1" : "0",
      origin: prompt.origin,
      kind: prompt.kind,
    }).catch(() => undefined);
    onDone();
  };

  return (
    <section className="perm-card" role="dialog" aria-label={t("perm.title")}>
      <div className="perm-head">
        <span className="perm-origin">{prompt.origin}</span>
        <span className="perm-action">
          {t("perm.wants")} <b>{t(KIND_KEYS[prompt.kind])}</b>
        </span>
      </div>
      <label className="perm-remember">
        <input type="checkbox" checked={remember} onChange={(e) => setRemember(e.target.checked)} />
        {t("perm.remember")}
      </label>
      <div className="perm-buttons">
        <button type="button" className="btn" onClick={() => answer(false)}>
          {t("perm.block")}
        </button>
        <button type="button" className="btn primary" onClick={() => answer(true)}>
          {t("perm.allow")}
        </button>
      </div>
    </section>
  );
}
