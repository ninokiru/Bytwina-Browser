import { useEffect, useState } from "react";
import { cmd } from "./tabs";
import Panel, { type MenuActions, type PanelKind } from "./Panel";
import { setLang, type Lang } from "./i18n";
import { applyAccent, applyMotion, applyRadius, applyTheme } from "./theme";

// Quy ước với Rust: mỗi bảng danh sách là MỘT webview riêng (xem
// browser::show_panel), nạp chính index.html này và nhận loại bảng qua biến
// toàn cục do init script đặt trước khi trang chạy. Bảng chỉ rộng bằng khung
// của nó nên trang phía sau vẫn hiện nguyên, không bị ẩn hay làm tối.
export default function SoloPanel({ kind: initialKind }: { kind: PanelKind }) {
  // Đổi bảng (vd. từ Dấu trang sang Ghi chú) thì đổi ngay trong khung này:
  // không phải đóng rồi tạo lại webview.
  const [kind, setKind] = useState<PanelKind>(initialKind);
  const [ready, setReady] = useState(false);
  const [privateMode, setPrivateMode] = useState(false);
  const [active, setActive] = useState<{ id: number; url: string; title: string } | null>(
    null,
  );

  useEffect(() => {
    void (async () => {
      // Cùng bộ khởi động với App.tsx: ngôn ngữ, giao diện, màu nhấn, bán kính…
      const read = (key: string) => cmd("settings_get", { key }).catch(() => null);
      const [lang, theme, accent, radius, motion] = await Promise.all([
        read("language"),
        read("theme"),
        read("accent"),
        read("radius"),
        read("reduceMotion"),
      ]);
      if (lang === "vi" || lang === "en") setLang(lang as Lang);
      applyTheme(typeof theme === "string" ? theme : "system");
      applyAccent(typeof accent === "string" ? accent : "default");
      applyRadius(typeof radius === "string" ? radius : "default");
      applyMotion(motion === "1");
      const s = (await cmd("state").catch(() => null)) as {
        tabs?: Array<{ id: number; url: string; title: string }>;
        activeTab?: number | null;
        private?: boolean;
      } | null;
      const tab = s?.tabs?.find((tb) => tb.id === s.activeTab);
      if (tab) setActive({ id: tab.id, url: tab.url, title: tab.title });
      setPrivateMode(!!s?.private);
      setReady(true);
    })();
  }, []);

  // Esc đóng bảng: cửa sổ này đang giữ focus nên phím không tới toolbar.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") void cmd("panel_hide").catch(() => undefined);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const close = () => void cmd("panel_hide").catch(() => undefined);

  // Bảng Ghi chú cần URL trang đang mở; các hành động của menu ⋮ không dùng tới
  // ở đây (menu vẫn vẽ trong webview toolbar) nên để trống.
  const menu: MenuActions = {
    url: active?.url ?? "",
    title: active?.title ?? "",
    zoom: 100,
    vertical: false,
    settingsPage: "",
    onNewTab: () => void cmd("new_tab").catch(() => undefined),
    onOpenFile: () => undefined,
    onOpenQRCode: () => undefined,
    onOpenColorPicker: () => undefined,
    onOpenTools: () => undefined,
    onBookmark: (url: string, title: string) =>
      void cmd("bookmark_add", { url, title }).catch(() => undefined),
    onZoom: () => undefined,
    onVertical: () => undefined,
    onOpenSettings: () => undefined,
    onExit: () => void cmd("exit").catch(() => undefined),
    onCheckUpdate: async () => "",
  };

  if (!ready) return null;

  return (
    <Panel
      kind={kind}
      onClose={close}
      onNavigate={(url) => {
        close();
        if (active) void cmd("navigate", { id: String(active.id), input: url });
      }}
      onOpen={(next) => {
        if (next === "settings") {
          // Cài đặt là tab thật phủ toàn cửa sổ: đóng bảng rồi mở tab nội bộ.
          close();
          void cmd("open_internal", { page: "settings" }).catch(() => undefined);
          return;
        }
        // Bảng khác: đổi ngay trong khung này, webview giữ nguyên.
        setKind(next);
      }}
      privateMode={privateMode}
      onHomeChange={() => undefined}
      menu={menu}
    />
  );
}
