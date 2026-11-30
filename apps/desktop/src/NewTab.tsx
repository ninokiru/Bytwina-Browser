import { useEffect, useMemo, useState } from "react";
import type { FormEvent } from "react";
import { cmd } from "./tabs";
import { t, useLang } from "./i18n";
import { GlassesIcon, SearchIcon, SettingsIcon, ShieldIcon } from "./Icons";
import { FaviconImg } from "./favicon";

interface Bookmark {
  id: number;
  title: string;
  url: string;
  folder: string;
}

interface HistoryItem {
  id: number;
  title: string;
  url: string;
  visitedAt: number;
}

interface QuickLink {
  title: string;
  url: string;
  color: string;
}

type NewTabLayout = "blank" | "dashboard" | "focus";

interface Props {
  privateMode: boolean;
  onNavigate: (input: string) => void;
  onOpenSettings: () => void;
  layout: NewTabLayout;
}

// Bộ nhớ đệm ngắn cho quick link: mở nhiều tab mới liên tiếp không phải chờ
// truy vấn SQLite lần nữa.
let linksCache: { links: QuickLink[]; at: number; private: boolean } | null = null;

// Trang tab mới: bố cục một cột giữa màn hình như trang chủ của các công cụ
// tìm kiếm (Brave/DuckDuckGo/Google), thêm quick link lấy từ dấu trang và
// lịch sử. Chỉ dùng IPC đã có, không cần thay đổi backend.
// Layout: "blank" (trắng), "dashboard" (đồng hồ + quick links), "focus" (quote + search).
export default function NewTab({ privateMode, onNavigate, onOpenSettings, layout }: Props) {
  const lang = useLang();
  const [query, setQuery] = useState("");
  const [links, setLinks] = useState<QuickLink[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [now, setNow] = useState(() => new Date());

  // Đồng hồ sống thay vì chụp một lần lúc mở tab: giữ trang có nhịp, không
  // nhảy giờ cũ khi tab để lâu.
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 15_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    let alive = true;
    const load = async () => {
      // Dùng lại kết quả vừa tải (trong 30 giây) để mở tab mới không phải chờ
      // SQLite mỗi lần, tránh cảm giác khựng.
      if (linksCache && Date.now() - linksCache.at < 30_000 && linksCache.private === privateMode) {
        setLinks(linksCache.links);
        setLoaded(true);
        return;
      }
      // Chế độ riêng tư không đọc lịch sử (Chrome cũng ẩn shortcut trong incognito);
      // dấu trang vẫn dùng được vì người dùng chủ động lưu.
      const [marks, hist] = await Promise.all([
        cmd("bookmark_list").catch(() => []),
        privateMode
          ? Promise.resolve([])
          : cmd("history_search", { query: "" }).catch(() => []),
      ]);
      if (!alive) return;
      const next = quickLinks((marks as Bookmark[]) ?? [], (hist as HistoryItem[]) ?? []);
      linksCache = { links: next, at: Date.now(), private: privateMode };
      setLinks(next);
      setLoaded(true);
    };
    void load();
    return () => {
      alive = false;
    };
  }, [privateMode]);

  const greeting = useMemo(() => {
    const h = now.getHours();
    if (h < 11) return t("newtab.morning");
    if (h < 18) return t("newtab.afternoon");
    return t("newtab.evening");
  }, [now]);

  const submit = (e?: FormEvent) => {
    e?.preventDefault();
    const q = query.trim();
    if (q) onNavigate(q);
  };

  // Layout: Blank - chỉ ô tìm kiếm
  if (layout === "blank") {
    return (
      <main className="newtab-page newtab-blank">
        <div className="newtab-inner">
          {privateMode && (
            <span className="newtab-private"><GlassesIcon /> {t("app.private")}</span>
          )}
          <form className="ntp-search" onSubmit={submit} role="search">
            <SearchIcon />
            <input autoFocus value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("newtab.placeholder")} aria-label={t("newtab.placeholder")} spellCheck={false} autoComplete="off" />
            <button type="submit" className="ntp-go" disabled={!query.trim()}>{t("newtab.search")}</button>
          </form>
        </div>
      </main>
    );
  }

  // Layout: Focus - quote + search
  if (layout === "focus") {
    const quotes = [
      "Cách tốt nhất để dự đoán tương lai là tự tạo ra nó. — Peter Drucker",
      "Đơn giản hóa, sau đó mới tối ưu hóa. — Elon Musk",
      "Code sạch là code dễ đọc, dễ hiểu, dễ sửa. — Robert Martin",
      "Đừng chờ hoàn hảo, hãy bắt đầu và hoàn thiện dần. — James Clear",
      "Thành công là kết quả của thói quen hàng ngày. — James Clear",
    ];
    const quote = quotes[Math.floor(Date.now() / 86400000) % quotes.length];

    return (
      <main className="newtab-page newtab-focus">
        <div className="newtab-inner">
          {privateMode && <span className="newtab-private"><GlassesIcon /> {t("app.private")}</span>}
          <blockquote className="ntp-quote">{quote}</blockquote>
          <form className="ntp-search" onSubmit={submit} role="search">
            <SearchIcon />
            <input autoFocus value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("newtab.placeholder")} aria-label={t("newtab.placeholder")} spellCheck={false} autoComplete="off" />
            <button type="submit" className="ntp-go" disabled={!query.trim()}>{t("newtab.search")}</button>
          </form>
        </div>
      </main>
    );
  }

  // Layout: Dashboard (mặc định) - clock + lời chào + search + quick links
  // Định dạng theo ngôn ngữ của ứng dụng chứ không theo locale của Windows:
  // trước đây giao diện tiếng Việt vẫn hiện "09:35 AM / Monday, November 30".
  const locale = lang === "vi" ? "vi-VN" : "en-US";
  const time = now.toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
    hour12: lang !== "vi",
  });
  const date = now.toLocaleDateString(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
  });

  return (
    <main className="newtab-page newtab-dashboard">
      <div className="newtab-inner">
        {privateMode && <span className="newtab-private"><GlassesIcon /> {t("app.private")}</span>}
        <div className="ntp-hero">
          <div className="newtab-brand"><img src="/app-logo.png" alt="" draggable={false} /><b>Bytwina</b></div>
          <div className="ntp-clock">
            <time dateTime={now.toISOString()}>{time}</time>
            <span>{date}</span>
          </div>
          <p className="newtab-greeting">{greeting}</p>
        </div>

        <form className="ntp-search" onSubmit={submit} role="search">
          <SearchIcon />
          <input autoFocus value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("newtab.placeholder")} aria-label={t("newtab.placeholder")} spellCheck={false} autoComplete="off" />
          <button type="submit" className="ntp-go" disabled={!query.trim()}>{t("newtab.search")}</button>
        </form>

        {links.length > 0 && (
          <section className="ntp-links">
            <header className="ntp-links-head">
              <h2>{t("newtab.shortcuts")}</h2>
              <button type="button" className="ntp-manage" onClick={onOpenSettings} title={t("bar.settings")}><SettingsIcon /><span>{t("newtab.customize")}</span></button>
            </header>
            <ul>{links.map((l) => (<li key={l.url}><button type="button" className="ntp-link" onClick={() => onNavigate(l.url)} title={l.url}><span className="ntp-link-icon" style={{ ["--tile" as string]: l.color }}><FaviconImg host={hostOf(l.url)} className="ntp-favicon-img" /><span className="ntp-fallback-letter">{letterOf(l.title || l.url)}</span></span><span className="ntp-link-label">{l.title || hostOf(l.url)}</span></button></li>))}</ul>
          </section>
        )}

        {loaded && links.length === 0 && (
          <div className="ntp-suggest"><span>{t("newtab.tryThese")}</span><div className="ntp-suggest-row">{(["news", "weather", "rate", "calendar"] as const).map((key) => (<button key={key} type="button" className="ntp-suggest-chip" onClick={() => onNavigate(t(`newtab.suggest.${key}`))}>{t(`newtab.suggest.${key}`)}</button>))}</div></div>
        )}

        <footer className="ntp-footer">
          <p className="ntp-privacy"><ShieldIcon /> {t("newtab.privacy")}</p>
          <p className="ntp-hint">{t("newtab.hint")}</p>
        </footer>
      </div>
    </main>
  );
}

// Dấu trang đứng trước (người dùng chủ động lưu), sau đó lịch sử gần đây.
// Mỗi tên miền chỉ một ô để lưới không lặp cùng một trang.
function quickLinks(marks: Bookmark[], hist: HistoryItem[]): QuickLink[] {
  const seen = new Set<string>();
  const out: QuickLink[] = [];
  const add = (title: string, url: string) => {
    if (out.length >= 10) return;
    if (!url.startsWith("https://") && !url.startsWith("http://")) return;
    const host = hostOf(url);
    if (!host || seen.has(host)) return;
    seen.add(host);
    out.push({ title: title || host, url, color: colorOf(host) });
  };
  for (const b of marks) add(b.title, b.url);
  for (const h of hist) add(h.title, h.url);
  return out;
}

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

function letterOf(text: string): string {
  const cleaned = hostOf(text) || text;
  return (cleaned.trim().charAt(0) || "?").toUpperCase();
}

function colorOf(seed: string): string {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) hash = (hash * 31 + seed.charCodeAt(i)) % 360;
  return `hsl(${hash} 58% 42%)`;
}
