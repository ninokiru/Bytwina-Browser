import { Fragment, createContext, useContext, useEffect, useState } from "react";
import type { ComponentType, ReactNode } from "react";
import { cmd } from "./tabs";
import { getLang, setLang, t, useLang, type Key, type Lang } from "./i18n";
import { ACCENTS, applyAccent, applyMotion, applyRadius, applyTheme } from "./theme";
import "./Appearance.css";
import PasswordVault from "./PasswordVault";
import SessionManager from "./SessionManager";
import Select from "./Select";
import {
  AlertIcon,
  BackupIcon,
  BoltIcon,
  CheckCircleIcon,
  ChevronRightIcon,
  CloseIcon,
  DownloadIcon,
  GlobeIcon,
  GridIcon,
  HomeIcon,
  KeyIcon,
  LayersIcon,
  LockIcon,
  PaletteIcon,
  PowerIcon,
  SearchIcon,
  SettingsIcon,
  ShieldIcon,
  TrashIcon,
  TranslateIcon,
  UserIcon,
} from "./Icons";

interface Diagnostics {
  appVersion: string;
  bundleVersion?: string | null;
  webviewVersion: string;
  os: string;
  windowsVersion?: string | null;
  dbAvailable: boolean;
}

interface AdblockStatus {
  enabled: boolean;
  ready: boolean;
  blocked: number;
  lists: string[];
  disabledLists: string[];
  disabledSites: string[];
  dir: string;
}

interface SitePermission {
  origin: string;
  kind: string;
  allowed: boolean;
}

interface BackupInfo {
  name: string;
  bytes: number;
  modifiedAt: number;
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

// Nhãn quyền theo kind; backend trả cùng bộ tên với bảng hỏi.
const PERM_KIND_KEYS: Record<string, Key> = {
  camera: "perm.kind.camera",
  microphone: "perm.kind.microphone",
  geolocation: "perm.kind.geolocation",
  notifications: "perm.kind.notifications",
  clipboard: "perm.kind.clipboard",
};

const ZOOM_OPTIONS = [50, 75, 90, 100, 110, 125, 150, 175, 200];

/// Danh sách công cụ tìm kiếm như Chrome: chọn một, lưu ngay, không còn bộ chọn
/// rời trên trang tab mới.
const ENGINES: { id: string; label: string; desc: Key }[] = [
  { id: "duckduckgo", label: "DuckDuckGo", desc: "settings.engineDuckDesc" },
  { id: "google", label: "Google", desc: "settings.engineGoogleDesc" },
  { id: "bing", label: "Bing", desc: "settings.engineBingDesc" },
  { id: "brave", label: "Brave Search", desc: "settings.engineBraveDesc" },
  { id: "ecosia", label: "Ecosia", desc: "settings.engineEcosiaDesc" },
  { id: "startpage", label: "Startpage", desc: "settings.engineStartpageDesc" },
  { id: "yahoo", label: "Yahoo", desc: "settings.engineYahooDesc" },
];

// Mỗi mục đều được backend đọc từ CSDL (settings_get/settings_set) và có tác dụng thật.
export default function Settings({
  privateMode,
  onHomeChange,
  onClose,
  initialPage,
}: {
  privateMode: boolean;
  onHomeChange: (url: string) => void;
  onClose: () => void;
  /// Menu ⋮ và tổ hợp phím mở thẳng một trang cụ thể (ví dụ Quyền riêng tư).
  initialPage?: string;
}) {
  useLang();
  const [lang, setLangState] = useState<Lang>(getLang());
  const [home, setHome] = useState("https://example.com/");
  const [engine, setEngine] = useState("duckduckgo");
  const [startup, setStartup] = useState("restore");
  const [downloadDir, setDownloadDir] = useState("");
  const [zoom, setZoom] = useState("100");
  const [theme, setTheme] = useState("system");
  const [accent, setAccent] = useState("default");
  const [radius, setRadius] = useState("default");
  const [reduceMotion, setReduceMotion] = useState(false);
  const [tabLayout, setTabLayout] = useState("horizontal");
  const [newTabLayout, setNewTabLayout] = useState("dashboard");
  const [workspace, setWorkspace] = useState("");
  const [workspaceError, setWorkspaceError] = useState("");
  const [clearOnExit, setClearOnExit] = useState(false);
  const [clearRange, setClearRange] = useState("all");
  const [sleep, setSleep] = useState("0");
  const [message, setMessage] = useState("");
  const [diag, setDiag] = useState<Diagnostics | null>(null);
  const [ab, setAb] = useState<AdblockStatus | null>(null);
  const [customRules, setCustomRules] = useState("");
  const [customRulesBusy, setCustomRulesBusy] = useState(false);
  const [perms, setPerms] = useState<SitePermission[]>([]);
  // Origin http:// người dùng đã cho phép nhớ (ADR-018).
  const [httpOrigins, setHttpOrigins] = useState<string[]>([]);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [backupBusy, setBackupBusy] = useState(false);
  // Tên bản lưu đã xếp hàng khôi phục (chỉ áp dụng khi mở lại ứng dụng).
  const [restoreQueued, setRestoreQueued] = useState("");
  const [abBusy, setAbBusy] = useState(false);
  const [abUpdated, setAbUpdated] = useState(0);
  // HTTPS-only: ép http:// thành https:// trước khi điều hướng.
  const [httpsOnly, setHttpsOnly] = useState(false);
  const [backupAuto, setBackupAuto] = useState(true);
  // Master–detail như Cốc Cốc/Chrome: mục lục chọn MỘT trang để hiện, không cuộn cả loạt.
  const [page, setPage] = useState<string>(initialPage ?? SECTIONS[0].id);
  const [query, setQuery] = useState("");
  // null: chưa kiểm tra được (plugin lỗi hoặc nền tảng không hỗ trợ).
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [resetArmed, setResetArmed] = useState(false);
  // Chống fingerprint: trạng thái bật/tắt cho toàn bộ phiên chạy.
  const [fingerprintEnabled, setFingerprintEnabled] = useState(false);
  // Toast "Đã lưu": đặt mốc thời gian khi lưu thành công, tự ẩn sau 1.6 giây.
  const [savedAt, setSavedAt] = useState(0);
  useEffect(() => {
    if (savedAt === 0) return;
    const id = setTimeout(() => setSavedAt(0), 1600);
    return () => clearTimeout(id);
  }, [savedAt]);

  const loadAdblock = () =>
    cmd("adblock_status")
      .then((s) => setAb(s as AdblockStatus))
      .catch(() => setAb(null));

  // Mốc cập nhật danh sách (giây Unix, chuỗi trong CSDL). 0 = chưa lần nào.
  const loadAdblockUpdated = () =>
    cmd("settings_get", { key: "adblockLastUpdate" })
      .then((v) => setAbUpdated(typeof v === "string" ? Number(v) || 0 : 0))
      .catch(() => setAbUpdated(0));

  // Tắt/bật một danh sách: Rust dựng lại engine rồi trả về danh sách mới.
  const toggleAdblockList = (name: string, on: boolean) => {
    setAbBusy(true);
    void cmd("adblock_list", { name, off: on ? "0" : "1" })
      .then(loadAdblock)
      .catch((e) => setMessage(String(e)))
      .finally(() => setAbBusy(false));
  };

  const openAdblockFolder = () => {
    void cmd("adblock_open_folder").catch((e) => setMessage(String(e)));
  };

  const loadCustomRules = () =>
    cmd("adblock_custom_get")
      .then((value) => setCustomRules(typeof value === "string" ? value : ""))
      .catch(() => setCustomRules(""));

  const saveCustomRules = () => {
    setCustomRulesBusy(true);
    void cmd("adblock_custom_set", { rules: customRules })
      .then(loadAdblock)
      .catch((e) => setMessage(String(e)))
      .finally(() => setCustomRulesBusy(false));
  };

  const loadPerms = () =>
    cmd("permission_list")
      .then((l) => setPerms(((l as SitePermission[]) ?? [])))
      .catch(() => setPerms([]));

  const forgetPerm = (origin: string) => {
    void cmd("permission_forget", { origin }).then(loadPerms).catch(() => undefined);
  };

  const loadHttpOrigins = () =>
    cmd("http_list")
      .then((l) => setHttpOrigins((l as string[]) ?? []))
      .catch(() => setHttpOrigins([]));

  const forgetHttpOrigin = (origin: string) => {
    void cmd("http_forget", { origin }).then(loadHttpOrigins).catch(() => undefined);
  };

  const loadBackups = () =>
    cmd("backup_list")
      .then((l) => setBackups((l as BackupInfo[]) ?? []))
      .catch(() => setBackups([]));

  const createBackup = () => {
    setBackupBusy(true);
    void cmd("backup_create")
      .then(() => {
        setMessage(t("settings.backupDone"));
        return loadBackups();
      })
      .catch((e) => setMessage(String(e)))
      .finally(() => setBackupBusy(false));
  };

  const restoreBackup = (name: string) => {
    void cmd("backup_restore", { name })
      .then(() => {
        setRestoreQueued(name);
        setMessage(t("settings.backupQueued"));
      })
      .catch((e) => setMessage(String(e)));
  };

  const deleteBackup = (name: string) => {
    void cmd("backup_delete", { name })
      .then(loadBackups)
      .catch((e) => setMessage(String(e)));
  };

  const openBackupFolder = () => {
    void cmd("backup_open_folder").catch((e) => setMessage(String(e)));
  };

  // Đọc lại toàn bộ giá trị đang lưu — dùng lúc mở trang và sau khi đặt lại.
  const loadAll = () => {
    const get = (key: string) =>
      cmd("settings_get", { key })
        .then((v) => (typeof v === "string" ? v : null))
        .catch(() => null);
    void Promise.all([
      get("homeUrl"),
      get("searchEngine"),
      get("startupMode"),
      get("downloadDir"),
      get("zoom"),
      get("theme"),
      get("clearOnExit"),
      get("sleepMinutes"),
      get("tabLayout"),
      get("newTabLayout"),
      get("workspace"),
      get("accent"),
    ]).then(([h, e, s, d, z, th, c, sl, tl, ntl, ws, ac]) => {
      if (h) setHome(h);
      if (e) setEngine(e);
      if (s) setStartup(s);
      if (d) setDownloadDir(d);
      if (z) setZoom(z);
      if (th) setTheme(th);
      setClearOnExit(c === "1");
      if (sl) setSleep(sl);
      if (tl) setTabLayout(tl);
      if (ntl) setNewTabLayout(ntl);
      if (ws) setWorkspace(ws);
      if (ac) setAccent(ac);
    });
    void get("radius").then((r) => {
      if (r) setRadius(r);
    });
    void get("httpsOnly").then((v) => setHttpsOnly(v === "1")).catch(() => undefined);
    void get("backupAuto").then((v) => setBackupAuto(v !== "0")).catch(() => undefined);
    void get("reduceMotion").then((m) => setReduceMotion(m === "1"));
    void loadAdblock();
    void loadAdblockUpdated();
    void loadPerms();
    void loadHttpOrigins();
    void loadBackups();
    void cmd("fingerprint_status")
      .then((v) => {
        const r = (v ?? {}) as { enabled?: boolean };
        setFingerprintEnabled(r.enabled === true);
      })
      .catch(() => undefined);
    // Mục "Bạn và Bytwina" hiện thông tin ngay, không cần bấm nút lấy chẩn đoán.
    void loadDiagnostics();
    void cmd("autostart_get")
      .then((v) => setAutostart(v === true))
      .catch(() => setAutostart(null));
  };

  useEffect(() => {
    loadAll();
  }, []);

  // Đang ở trang Cài đặt mà bấm Ctrl+Shift+Del: đổi trang con theo yêu cầu mới.
  useEffect(() => {
    if (!initialPage) return;
    setPage(initialPage);
    setQuery("");
  }, [initialPage]);

  const save = (key: string, value: string) => {
    void cmd("settings_set", { key, value })
      .then(() => setSavedAt(Date.now()))
      .catch(() => undefined);
  };

  const changeLang = (next: Lang) => {
    setLang(next);
    setLangState(next);
    save("language", next);
  };

  const saveHome = () => {
    save("homeUrl", home);
    onHomeChange(home);
  };

  const changeTheme = (next: string) => {
    setTheme(next);
    applyTheme(next);
    save("theme", next);
  };

  const changeAccent = (next: string) => {
    setAccent(next);
    applyAccent(next);
    save("accent", next);
  };

  const changeRadius = (next: string) => {
    setRadius(next);
    applyRadius(next);
    save("radius", next);
  };

  const changeMotion = (on: boolean) => {
    setReduceMotion(on);
    applyMotion(on);
    save("reduceMotion", on ? "1" : "0");
  };

  const changeZoom = (next: string) => {
    setZoom(next);
    void cmd("zoom_set", { percent: next }).catch(() => undefined);
  };

  const changeTabLayout = (next: string) => {
    setTabLayout(next);
    void cmd("tab_layout", { layout: next }).catch(() => undefined);
  };

  const changeNewTabLayout = (next: string) => {
    setNewTabLayout(next);
    void cmd("settings_set", { key: "newTabLayout", value: next }).catch(() => undefined);
  };

  // Workspace chỉ áp dụng khi tạo webview mới, nên backend tải lại tab đang mở.
  const saveWorkspace = () => {
    const name = workspace.trim();
    if (!/^[A-Za-z0-9_-]{0,24}$/.test(name)) {
      setWorkspaceError(t("settings.workspaceInvalid"));
      return;
    }
    setWorkspaceError("");
    void cmd("workspace_set", { name })
      .then(() => setWorkspace(name))
      .catch(() => setWorkspaceError(t("settings.workspaceInvalid")));
  };

  const clearData = () => {
    void cmd("clear_data", { range: clearRange })
      .then((r) => {
        // Backend trả số bản ghi khi xóa theo khoảng; "all" trả null vì nó xóa trắng.
        const res = (r ?? {}) as { history?: number | null };
        setMessage(
          typeof res.history === "number"
            ? t("settings.clearedCount").replace("{n}", String(res.history))
            : t("settings.cleared"),
        );
      })
      .catch(() => setMessage(t("settings.clearFailed")));
  };

  const loadDiagnostics = () => {
    void cmd("diagnostics").then((d) => setDiag(d as Diagnostics));
  };

// Dựng bản tóm tắt "nhãn: giá trị" để dán kèm khi báo lỗi — không tự gửi đi đâu.
const copyDiagnostics = () => {
 const storage = diag ? (diag.dbAvailable ? t("settings.storageOk") : t("settings.storageOff")) : "—";
 const rows = [
 `${t("settings.version")}: ${diag?.appVersion ?? "—"}`,
 `${t("settings.webview")}: ${diag?.webviewVersion ?? "—"}`,
 ...(diag?.windowsVersion ? [`${t("settings.windows")}: ${diag.windowsVersion}`] : []),
 `${t("settings.storage")}: ${storage}`,
 ];
 void navigator.clipboard
 .writeText(rows.join("\n"))
 .then(() => setMessage(t("settings.copied")))
 .catch(() => undefined);
};

  const changeAdblock = (on: boolean) => {
    setAb((v) => (v ? { ...v, enabled: on } : v));
    void cmd("adblock_set", { on: on ? "1" : "0" }).catch(() => undefined);
  };

  // Tải danh sách và dựng lại engine chạy ở luồng nền nên phải khoá nút.
  const updateAdblock = () => {
    setAbBusy(true);
    void cmd("adblock_update")
      .then((v) => {
        const updated = (v ?? {}) as { updated?: number };
        setAbUpdated(typeof updated.updated === "number" ? updated.updated : 0);
        return loadAdblock();
      })
      .catch(() => undefined)
      .finally(() => setAbBusy(false));
  };

  const changeAutostart = (on: boolean) => {
    setAutostart(on);
    void cmd("autostart_set", { on: on ? "1" : "0" }).catch((e) => {
      // Windows có thể từ chối ghi khoá Run: trả lại đúng trạng thái thật.
      setAutostart(!on);
      setMessage(String(e));
    });
  };

  const openDefaultApps = () => {
    void cmd("open_default_apps").catch((e) => setMessage(String(e)));
  };

  const resetSettings = () => {    setResetArmed(false);
    void cmd("settings_reset")
      .then(() => {
        applyTheme("system");
        applyAccent("default");
        setAccent("default");
        applyRadius("default");
        setRadius("default");
        applyMotion(false);
        setReduceMotion(false);
        setMessage(t("settings.resetDone"));
        loadAll();
      })
      .catch((e) => setMessage(String(e)));
  };

  // Gom theo origin vì backend xóa luật theo trang, không theo từng quyền.
  const permOrigins: [string, SitePermission[]][] = Object.entries(
    perms.reduce<Record<string, SitePermission[]>>((acc, p) => {
      const list = acc[p.origin] ?? [];
      list.push(p);
      acc[p.origin] = list;
      return acc;
    }, {}),
  );

  // Kết quả tìm kiếm: khớp nhãn đã dịch hoặc từ khóa không dấu của mục.
  const q = fold(query.trim());
  const matches = q
    ? SECTIONS.filter((s) => fold(t(s.label)).includes(q) || fold(s.keywords).includes(q))
    : [];

  return (
    <div className="settings-page">
      <aside className="settings-nav">
        <div className="settings-nav-head">
          <img src="/brand-mark.png" alt="" />
          <span>{t("bar.settings")}</span>
        </div>
        {SECTIONS.map((s, i) => (
          <Fragment key={s.id}>
 {i > 0 && SECTIONS[i - 1].group !== s.group && <div className="settings-nav-sep" />}
 {i === 0 || SECTIONS[i - 1].group !== s.group ? (
 <p className="settings-nav-group">{t(GROUP_LABELS[s.group])}</p>
 ) : null}
            <button
              type="button"
              className={`settings-nav-item${page === s.id ? " active" : ""}`}
              onClick={() => {
                setPage(s.id);
                setQuery("");
              }}
            >
              <s.icon />
              <span>{t(s.nav ?? s.label)}</span>
            </button>
          </Fragment>
        ))}
        <div className="settings-nav-sep" />
        <button type="button" className="settings-nav-item" onClick={onClose}>
          <CloseIcon />
          <span>{t("panel.close")}</span>
        </button>
      </aside>
      <main className="settings-main">
        <div className="settings">
          <label className="settings-search">
            <SearchIcon />
            <input
              placeholder={t("settings.searchPlaceholder")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
          {query.trim() !== "" && (
            <div className="settings-results">
              {matches.length === 0 ? (
                <p className="hint">{t("settings.searchEmpty")}</p>
              ) : (
                matches.map((s) => (
                  <button
                    key={s.id}
                    type="button"
                    className="settings-result"
                    onClick={() => {
                      setPage(s.id);
                      setQuery("");
                    }}
                  >
                    <s.icon />
                    <span>{t(s.label)}</span>
                    <ChevronRightIcon />
                  </button>
                ))
              )}
            </div>
          )}
          <PageCtx.Provider value={{ page, searching: query.trim() !== "" }}>
          <Section id="settings-you" title={t("settings.you")} lede={t("settings.youLede")}>
 <dl className="diag">
 <dt>{t("settings.version")}</dt>
 <dd>{diag?.appVersion ?? "—"}</dd>
 {diag?.bundleVersion && diag.bundleVersion !== diag.appVersion ? (
 <>
 <dt>{t("settings.bundleVersion")}</dt>
 <dd>{diag.bundleVersion}</dd>
 </>
 ) : null}
 <dt>{t("settings.webview")}</dt>
 <dd>{diag?.webviewVersion ?? "—"}</dd>
 {diag?.windowsVersion ? (
 <>
 <dt>{t("settings.windows")}</dt>
 <dd>{diag.windowsVersion}</dd>
 </>
 ) : null}
 <dt>{t("settings.storage")}</dt>
 <dd>
 {diag ? (
 <span className={`diag-status ${diag.dbAvailable ? "ok" : "bad"}`}>
 <span className="diag-dot" />
 {diag.dbAvailable ? t("settings.storageOk") : t("settings.storageOff")}
 </span>
 ) : (
 "—"
 )}
 </dd>
 </dl>
 <p className="hint">{t("settings.youHint")}</p>
 <div className="settings-actions">
 <button type="button" className="btn primary" onClick={copyDiagnostics}>
 {t("settings.copyInfo")}
 </button>
 <button type="button" className="btn" onClick={loadDiagnostics}>
 {t("settings.runDiagnostics")}
 </button>
 </div>
 </Section>

          <Section id="settings-appearance" title={t("settings.appearance")} lede={t("settings.appearanceLede")}>
            <div className="settings-row">
              {t("settings.theme")}
              <Select
                value={theme}
                onChange={changeTheme}
                ariaLabel={t("settings.theme")}
                options={[
                  { value: "system", label: t("settings.themeSystem") },
                  { value: "light", label: t("settings.themeLight") },
                  { value: "dark", label: t("settings.themeDark") },
                ]}
              />
            </div>
            <p className="settings-label">{lang === "en" ? "Accent color" : "Màu nhấn"}</p>
            <div className="accent-row" role="radiogroup" aria-label={lang === "en" ? "Accent color" : "Màu nhấn"}>
              {ACCENTS.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  role="radio"
                  aria-checked={accent === a.id}
                  aria-label={lang === "en" ? a.labelEn : a.label}
                  title={lang === "en" ? a.labelEn : a.label}
                  className={`accent-swatch${accent === a.id ? " on" : ""}`}
                  style={{ background: a.color || "var(--text)" }}
                  onClick={() => changeAccent(a.id)}
                />
              ))}
            </div>
            <div className="settings-row">
              {lang === "en" ? "Corner radius" : "Độ bo góc"}
              <Select
                value={radius}
                onChange={changeRadius}
                options={[
                  { value: "default", label: lang === "en" ? "Default" : "Mặc định" },
                  { value: "sharp", label: lang === "en" ? "Square" : "Vuông" },
                  { value: "round", label: lang === "en" ? "Rounder" : "Tròn hơn" },
                ]}
              />
            </div>
            <label className="settings-row">
              {lang === "en" ? "Reduce motion" : "Giảm chuyển động"}
              <input type="checkbox" checked={reduceMotion} onChange={(e) => changeMotion(e.target.checked)} />
            </label>
            <div className="settings-row">
              {t("settings.zoom")}
              <Select
                value={zoom}
                onChange={(v) => changeZoom(v)}
                ariaLabel={t("settings.zoom")}
                options={ZOOM_OPTIONS.map((z) => ({ value: String(z), label: `${z}%` }))}
              />
            </div>
          </Section>

          <Section id="settings-layout" title={t("settings.layout")} lede={t("settings.layoutLede")}>
            <div className="settings-row">
              {t("settings.tabLayout")}
              <Select
                value={tabLayout}
                onChange={changeTabLayout}
                options={[
                  { value: "horizontal", label: t("settings.layoutHorizontal") },
                  { value: "vertical", label: t("settings.layoutVertical") },
                ]}
              />
            </div>
            <p className="hint">{t("settings.layoutHint")}</p>
            <label className="settings-stack">
              {t("settings.workspaceName")}
              <input
                className="field"
                value={workspace}
                placeholder={t("settings.workspacePlaceholder")}
                onChange={(e) => setWorkspace(e.target.value)}
                onBlur={saveWorkspace}
              />
            </label>
            <p className="hint">{t("settings.workspaceHint")}</p>
            {workspaceError && (
              <p className="hint">
                <AlertIcon /> {workspaceError}
              </p>
            )}
          </Section>

          <Section id="settings-newtab" title={t("settings.newTabPage")} lede={t("settings.newtabLede")}>
            <div className="settings-row">
              {t("settings.newTabLayout")}
              <Select
                value={newTabLayout}
                onChange={changeNewTabLayout}
                options={[
                  { value: "blank", label: t("settings.newTabBlank") },
                  { value: "dashboard", label: t("settings.newTabDashboard") },
                  { value: "focus", label: t("settings.newTabFocus") },
                ]}
              />
            </div>
            <p className="hint">{t("settings.newTabHint")}</p>
          </Section>

          <Section id="settings-search" title={t("settings.search")} lede={t("settings.searchLede")}>
            <p className="settings-label">{t("settings.searchEngine")}</p>
            <div className="choice-list" role="radiogroup" aria-label={t("settings.searchEngine")}>
              {ENGINES.map((en) => (
                <label key={en.id} className={`choice${engine === en.id ? " on" : ""}`}>
                  <input
                    type="radio"
                    name="searchEngine"
                    value={en.id}
                    checked={engine === en.id}
                    onChange={() => {
                      setEngine(en.id);
                      save("searchEngine", en.id);
                    }}
                  />
                  <span className="choice-text">
                    <b>{en.label}</b>
                    <small>{t(en.desc)}</small>
                  </span>
                </label>
              ))}
            </div>
            <label className="settings-stack">
              {t("settings.homepage")}
              <input
                className="field"
                value={home}
                onChange={(e) => setHome(e.target.value)}
                onBlur={saveHome}
              />
            </label>
            <p className="hint">{t("settings.homeHint")}</p>
            <label className="settings-row">
              {t("settings.httpsOnly")}
              <input
                type="checkbox"
                checked={httpsOnly}
                onChange={(e) => {
                  setHttpsOnly(e.target.checked);
                  save("httpsOnly", e.target.checked ? "1" : "0");
                }}
              />
            </label>
            <p className="hint">{t("settings.httpsOnlyHint")}</p>
          </Section>

          <Section id="settings-startup" title={t("settings.startup")} lede={t("settings.startupLede")}>
            <div className="settings-row">
              {t("settings.startup")}
              <Select
                value={startup}
                onChange={(v) => {
                  setStartup(v);
                  save("startupMode", v);
                }}
                options={[
                  { value: "restore", label: t("settings.startupRestore") },
                  { value: "home", label: t("settings.startupHome") },
                  { value: "blank", label: t("settings.startupBlank") },
                ]}
              />
            </div>
            <p className="hint">{t("settings.startupHint")}</p>
          </Section>

          <Section id="settings-sessions" title={t("settings.sessions")} lede={t("settings.sessionsLede")}>
            <SessionManager />
          </Section>

          <Section id="settings-privacy" title={t("settings.privacy")} lede={t("settings.privacyLede")}>
            <label className="settings-row">
              {t("settings.privateMode")}
              <input
                type="checkbox"
                checked={privateMode}
                onChange={(e) => void cmd("private_set", { on: e.target.checked ? "1" : "0" })}
              />
            </label>
            <p className="hint">{t("settings.privateHint")}</p>
            <label className="settings-row">
              {t("settings.clearOnExit")}
              <input
                type="checkbox"
                checked={clearOnExit}
                onChange={(e) => {
                  setClearOnExit(e.target.checked);
                  save("clearOnExit", e.target.checked ? "1" : "0");
                }}
              />
            </label>
            <p className="hint">{t("settings.clearOnExitHint")}</p>
            <p className="hint">
              {t("settings.cookies")}: {t("settings.cookiesNote")}
            </p>
            <label className="settings-row">
              {t("settings.fingerprint")}
              <input
                type="checkbox"
                checked={fingerprintEnabled}
                onChange={(e) => {
                  const want = e.target.checked;
                  setFingerprintEnabled(want);
                  void cmd("fingerprint_toggle")
                    .then((v) => {
                      const r = (v ?? {}) as { enabled?: boolean };
                      if (typeof r.enabled === "boolean") setFingerprintEnabled(r.enabled);
                    })
                    .catch(() => setFingerprintEnabled(!want));
                }}
              />
            </label>
            <p className="hint">{t("settings.fingerprintHint")}</p>
            {/* Chỉ đọc: HTTP không mã hóa đã bị chặn theo điều khoản, không có công tắc giả. */}
            <div className="settings-row">
              HTTPS-First
              <span className="settings-badge">
                {lang === "en" ? "Always on (terms)" : "Luôn bật (theo điều khoản)"}
              </span>
            </div>
            <div className="settings-row">
              {t("settings.clearRange")}
              <Select
                value={clearRange}
                onChange={(v) => setClearRange(v)}
                options={[
                  { value: "hour", label: t("settings.clearRangeHour") },
                  { value: "day", label: t("settings.clearRangeDay") },
                  { value: "week", label: t("settings.clearRangeWeek") },
                  { value: "all", label: t("settings.clearRangeAll") },
                ]}
              />
            </div>
            <p className="hint">{t("settings.clearRangeHint")}</p>
            <button type="button" className="btn danger" onClick={clearData}>
              <TrashIcon /> {t("settings.clearData")}
            </button>
            {message && (
              <p className="hint ok">
                <CheckCircleIcon /> {message}
              </p>
            )}
          </Section>

          <Section id="settings-permissions" title={t("settings.permissions")} lede={t("settings.permissionsLede")}>
            <p className="hint">{t("settings.permissionsHint")}</p>
            {permOrigins.length === 0 ? (
 <div className="empty-state">
 <ShieldIcon />
 <p className="empty-title">{t("settings.permissionsEmpty")}</p>
 <p className="empty-desc">{t("settings.permissionsEmptyDesc")}</p>
 </div>
            ) : (
              <ul className="permission-list">
                {permOrigins.map(([origin, items]) => (
                  <li key={origin}>
                    <span className="permission-origin">{origin}</span>
                    <span className="permission-kinds">
                      {items
                        .map(
                          (p) =>
                            `${t(PERM_KIND_KEYS[p.kind] ?? "perm.title")} ${
                              p.allowed ? t("perm.allow") : t("perm.block")
                            }`,
                        )
                        .join(", ")}
                    </span>
                    <button type="button" className="btn" onClick={() => forgetPerm(origin)}>
                      {t("settings.permissionsRemove")}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </Section>

          <Section id="settings-http" title={t("settings.http")} lede={t("settings.httpLede")}>
            <p className="hint">{t("settings.httpHint")}</p>
            {httpOrigins.length === 0 ? (
 <div className="empty-state">
 <GlobeIcon />
 <p className="empty-title">{t("settings.httpEmpty")}</p>
 <p className="empty-desc">{t("settings.httpEmptyDesc")}</p>
 </div>
            ) : (
              <ul className="permission-list">
                {httpOrigins.map((origin) => (
                  <li key={origin} className="permission-single">
                    <span className="permission-origin">{origin}</span>
                    <button type="button" className="btn" onClick={() => forgetHttpOrigin(origin)}>
                      {t("settings.httpRemove")}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </Section>

          <Section id="settings-adblock" title={t("settings.adblock")} lede={t("settings.adblockLede")}>
            <label className="settings-row">
              {t("settings.adblockRow")}
              <input
                type="checkbox"
                checked={ab?.enabled ?? true}
                onChange={(e) => changeAdblock(e.target.checked)}
              />
            </label>
 <p className="settings-label">{t("settings.adblockLists")}</p>
            {ab && ab.lists.length > 0 ? (
              <ul className="permission-list">
                {ab.lists.map((name) => (
                  <li key={name} className="permission-single">
                    <span className="permission-origin">{name}</span>
                    <input
                      type="checkbox"
                      aria-label={name}
                      checked={!(ab.disabledLists ?? []).includes(name)}
                      disabled={abBusy}
                      onChange={(e) => toggleAdblockList(name, e.target.checked)}
                    />
                  </li>
                ))}
              </ul>
            ) : (
              <p className="hint">{t("settings.adblockNone")}</p>
            )}
            <p className="hint">
              {t("settings.adblockBlocked")}: {ab?.blocked ?? 0} ·{" "}
              {t("settings.adblockUpdated")}:{" "}
              {abUpdated > 0
                ? new Date(abUpdated * 1000).toLocaleDateString()
                : t("settings.adblockNever")}
            </p>
            <p className="hint">{t("settings.adblockHint")}</p>
 <div className="settings-actions">
 <button type="button" className="btn primary" disabled={abBusy} onClick={updateAdblock}>
 {abBusy ? t("settings.adblockUpdating") : t("settings.adblockUpdate")}
 </button>
 <button type="button" className="btn" onClick={openAdblockFolder}>
 {t("settings.adblockFolder")}
 </button>
 </div>
 <p className="settings-label">{t("settings.customRulesTitle")}</p>
 <p className="hint">{t("settings.customRulesHint")}</p>
 <textarea
 className="field settings-custom-rules"
              value={customRules}
              onChange={(e) => setCustomRules(e.target.value)}
              onFocus={loadCustomRules}
              placeholder={"example.com##.sponsor\n||ads.example^"}
              aria-label={t("settings.customRulesAria")}
            />
 <div className="settings-actions">
 <button type="button" className="btn" disabled={customRulesBusy} onClick={saveCustomRules}>
 {customRulesBusy ? t("settings.customRulesSaving") : t("settings.customRulesSave")}
 </button>
 </div>
          </Section>

          <Section id="settings-performance" title={t("settings.performance")} lede={t("settings.performanceLede")}>
            <div className="settings-row">
              {t("settings.sleep")}
              <Select
                value={sleep}
                onChange={(v) => {
                  setSleep(v);
                  save("sleepMinutes", v);
                }}
                options={[
                  { value: "0", label: t("settings.sleepOff") },
                  { value: "5", label: "5 min" },
                  { value: "15", label: "15 min" },
                  { value: "30", label: "30 min" },
                ]}
              />
            </div>
            <p className="hint">{t("settings.performanceHint")}</p>
          </Section>

          <Section id="settings-downloads" title={t("settings.downloads")} lede={t("settings.downloadsLede")}>
            <input
              className="field"
              value={downloadDir}
              placeholder={t("settings.downloadDirPlaceholder")}
              onChange={(e) => setDownloadDir(e.target.value)}
              onBlur={() => save("downloadDir", downloadDir.trim())}
            />
            <p className="hint">
              <DownloadIcon /> {t("settings.downloadDirHint")}
            </p>
            <p className="hint">{t("settings.downloadsHint")}</p>
          </Section>

          <Section id="settings-backup" title={t("settings.backup")} lede={t("settings.backupLede")}>
            <p className="hint">{t("settings.backupHint")}</p>
            <label className="settings-row">
              {t("settings.backupAuto")}
              <input
                type="checkbox"
                checked={backupAuto}
                onChange={(e) => {
                  setBackupAuto(e.target.checked);
                  save("backupAuto", e.target.checked ? "1" : "0");
                }}
              />
            </label>
            <p className="hint">{t("settings.backupAutoHint")}</p>
            <div className="settings-row-actions">
              <button type="button" className="btn" disabled={backupBusy} onClick={createBackup}>
                {backupBusy ? t("settings.backupDoing") : t("settings.backupCreate")}
              </button>
              <button type="button" className="btn" onClick={openBackupFolder}>
                {t("settings.backupFolder")}
              </button>
            </div>
            {backups.length === 0 ? (
 <div className="empty-state">
 <BackupIcon />
 <p className="empty-title">{t("settings.backupEmpty")}</p>
 <p className="empty-desc">{t("settings.backupEmptyDesc")}</p>
 </div>
            ) : (
              <ul
                style={{
                  listStyle: "none",
                  margin: 0,
                  padding: 0,
                  display: "flex",
                  flexDirection: "column",
                  gap: 6,
                }}
              >
                {backups.map((b) => (
                  <li
                    key={b.name}
                    style={{ display: "flex", gap: 10, alignItems: "center", fontSize: 12.5 }}
                  >
                    <span style={{ flex: "1 1 auto", overflowWrap: "anywhere" }}>{b.name}</span>
                    <span style={{ color: "var(--muted)" }}>{formatBytes(b.bytes)}</span>
                    <span style={{ color: "var(--muted)" }}>
                      {new Date(b.modifiedAt * 1000).toLocaleString()}
                    </span>
                    {restoreQueued === b.name ? (
                      <span style={{ color: "var(--accent)" }}>{t("settings.backupQueuedTag")}</span>
                    ) : (
                      <button type="button" className="btn" onClick={() => restoreBackup(b.name)}>
                        {t("settings.backupRestore")}
                      </button>
                    )}
                    <button type="button" className="btn" onClick={() => deleteBackup(b.name)}>
                      {t("settings.backupDelete")}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            {restoreQueued && <p className="hint">{t("settings.backupRestart")}</p>}
          </Section>

          <Section id="settings-languages" title={t("settings.languages")} lede={t("settings.languagesLede")}>
            <div className="settings-row">
              {t("settings.language")}
              <Select
                value={lang}
                onChange={(v) => changeLang(v as Lang)}
                options={[
                  { value: "vi", label: t("settings.langVi") },
                  { value: "en", label: t("settings.langEn") },
                ]}
              />
            </div>
          </Section>

          <Section id="settings-passwords" title={t("settings.passwords")} lede={t("settings.passwordsLede")}>
            <PasswordVault />
          </Section>

          <Section id="settings-system" title={t("settings.system")} lede={t("settings.systemLede")}>
            <label className="settings-row">
              {t("settings.autostart")}
              <input
                type="checkbox"
                checked={autostart === true}
                disabled={autostart === null}
                onChange={(e) => changeAutostart(e.target.checked)}
              />
            </label>
            <p className="hint">
              {autostart === null ? t("settings.autostartUnknown") : t("settings.autostartHint")}
            </p>
            <button type="button" className="btn" onClick={openDefaultApps}>
              {t("settings.openDefaultApps")}
            </button>
            <p className="hint">{t("settings.defaultAppsHint")}</p>
            {resetArmed ? (
              <>
                <p className="hint">{t("settings.resetConfirm")}</p>
                <button type="button" className="btn danger" onClick={resetSettings}>
                  {t("settings.resetNow")}
                </button>
                <button type="button" className="btn" onClick={() => setResetArmed(false)}>
                  {t("settings.resetCancel")}
                </button>
              </>
            ) : (
              <button type="button" className="btn" onClick={() => setResetArmed(true)}>
                {t("settings.reset")}
              </button>
            )}
            {message && (
              <p className="hint ok">
                <CheckCircleIcon /> {message}
              </p>
            )}
          </Section>
          </PageCtx.Provider>
        </div>
        {savedAt !== 0 && (
          <div key={savedAt} className="settings-toast" role="status" aria-live="polite">
            <CheckCircleIcon /> {lang === "en" ? "Saved" : "Đã lưu"}
          </div>
        )}
      </main>
    </div>
  );
}

function Section({ id, title, lede, children }: { id: string; title: string; lede?: string; children: ReactNode }) {
  // Master–detail: Section không được chọn không render gì cả, nên trang chỉ dài
  // bằng đúng mục đang xem như Cốc Cốc/Chrome.
  const { page, searching } = useContext(PageCtx);
 if (searching || page !== id) return null;
 const meta = SECTIONS.find((x) => x.id === id);
  return (
    <section id={id} className="settings-section">
 <div className="settings-head">
 {meta ? (
 <span className="settings-head-icon" aria-hidden="true">
 <meta.icon />
 </span>
 ) : null}
 <h2 className="settings-title">{title}</h2>
 </div>
 {lede ? <p className="settings-lede">{lede}</p> : null}
      {children}
    </section>
  );
}

// Trang đang mở + có đang tìm kiếm không. Đưa qua context để 13 khối JSX con
// không phải nhận thêm prop nào.
const PageCtx = createContext<{ page: string; searching: boolean }>({
  page: "",
  searching: false,
});

/// Mục lục trái của trang Cài đặt: mỗi mục có icon, thuộc một nhóm phân cách,
/// và thứ tự phải khớp thứ tự các thẻ trong ô nội dung.
/// `keywords` là từ khóa tìm kiếm, viết không dấu vì ô tìm kiếm bỏ dấu trước khi so.
const GROUP_LABELS: Key[] = ["settings.groupBrowse", "settings.groupPrivacy", "settings.groupTools"];

const SECTIONS: { id: string; label: Key; nav?: Key; icon: ComponentType; group: number; keywords: string }[] =
  [
    { id: "settings-you", label: "settings.you", icon: UserIcon, group: 0, keywords: "phien ban version webview du tru chan doan toan" },
    { id: "settings-appearance", label: "settings.appearance", icon: PaletteIcon, group: 0, keywords: "mau sang toi dark theme phong to zoom" },
    { id: "settings-layout", label: "settings.layout", nav: "settings.navWorkspace", icon: GridIcon, group: 0, keywords: "tab doc ngang layout vertical chia man hinh" },
    { id: "settings-newtab", label: "settings.newTabPage", icon: HomeIcon, group: 0, keywords: "trang moi new tab blank dashboard focus trong" },
    { id: "settings-search", label: "settings.search", icon: SearchIcon, group: 0, keywords: "cong cu tim kiem engine google duckduckgo trang chu homepage" },
    { id: "settings-startup", label: "settings.startup", icon: PowerIcon, group: 0, keywords: "khoi dong phien truoc restore" },
    { id: "settings-sessions", label: "settings.sessions", icon: LayersIcon, group: 0, keywords: "phien session luu ten tab restore khoi phuc" },
    { id: "settings-privacy", label: "settings.privacy", icon: LockIcon, group: 1, keywords: "rieng tu an danh cookie xoa lich su download data" },
    { id: "settings-permissions", label: "settings.permissions", nav: "settings.navPermissions", icon: KeyIcon, group: 1, keywords: "quyen camera micro thong bao vi tri clipboard site" },
    { id: "settings-http", label: "settings.http", nav: "settings.navHttp", icon: GlobeIcon, group: 1, keywords: "http khong ma hoa origin cho phep router nas may in noi bo" },
    { id: "settings-adblock", label: "settings.adblock", nav: "settings.navAdblock", icon: ShieldIcon, group: 1, keywords: "chan quang cao tracker easylist abpvn" },
    { id: "settings-performance", label: "settings.performance", icon: BoltIcon, group: 1, keywords: "hieu suat ram tab ngu sleep memory" },
    { id: "settings-downloads", label: "settings.downloads", icon: DownloadIcon, group: 1, keywords: "tai file thu muc downloads" },
    { id: "settings-backup", label: "settings.backup", nav: "settings.navBackup", icon: BackupIcon, group: 1, keywords: "sao luu phuc hoi restore backup du phong database" },
    { id: "settings-languages", label: "settings.languages", icon: TranslateIcon, group: 1, keywords: "ngon ngu tieng viet english language" },
    { id: "settings-passwords", label: "settings.passwords", icon: KeyIcon, group: 2, keywords: "mat khau tu dong dien vault autofill" },
    { id: "settings-system", label: "settings.system", icon: SettingsIcon, group: 2, keywords: "trinh duyet mac dinh khoi dong cung windows dat lai reset" },
  ];

/// Bỏ dấu tiếng Việt để gõ "mat khau" vẫn khớp "mật khẩu".
function fold(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .replace(/đ/g, "d")
    .toLowerCase();
}
