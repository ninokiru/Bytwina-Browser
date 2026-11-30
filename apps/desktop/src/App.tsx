import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { cmd, type BrowserStatePayload, type TabInfo } from "./tabs";
import Panel, { type PanelKind } from "./Panel";
import PermissionPrompt, { type PermissionPrompt as SitePrompt } from "./PermissionPrompt";
import HttpPrompt, { type HttpAsk } from "./HttpPrompt";
import NewTab from "./NewTab";
import Onboarding from "./Onboarding";
import UpdateWelcome from "./UpdateWelcome";
import { TERMS_SECTIONS } from "./terms";
import { setLang, t, useLang, type Lang } from "./i18n";
import { applyAccent, applyMotion, applyRadius, applyTheme } from "./theme";
import "./Polish.css";
import { evaluateWithUnits } from "./calc";
import { FaviconImg } from "./favicon";
import CommandPalette, { type PaletteAction } from "./CommandPalette";
import ShortcutHelp from "./ShortcutHelp";
import ToolsPanel from "./ToolsPanel";
import FileViewer from "./FileViewer";
import QRCodeView from "./QRCodeView";
import DownloadOverlay from "./DownloadOverlay";
import ColorPicker from "./ColorPicker";
import FindBar from "./FindBar";
import BookmarksBar from "./BookmarksBar";
import ReaderView from "./ReaderView";
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  CloseIcon,
  BookmarkPlusIcon,
  FileTextIcon,
  GlassesIcon,
  GlobeIcon,
  GridIcon,
  HomeIcon,
  LockIcon,
  MoreIcon,
  PinIcon,
  KeyIcon,
  PlusIcon,
  CopyIcon,
  ReloadIcon,
  SettingsIcon,
  ShieldIcon,
  SplitIcon,
  StarIcon,
  StopIcon,
  TagIcon,
} from "./Icons";

// Trang chủ mặc định là thẻ mới (Chrome cũng vậy): bấm Home khi chưa đặt
// trang chủ sẽ quay về trang thẻ mới thay vì một trang mẫu trên mạng.
const DEFAULT_HOME = "about:blank";
// Chiều cao thanh công cụ dựng sẵn và hàng dấu trang: phải khớp TOOLBAR_HEIGHT
// trong browser.rs và --toolbar-h/--bm-bar-h trong styles.css.
const TOOLBAR_BASE_H = 96;
const BOOKMARKS_BAR_H = 34;
// Chiều cao dự phòng của khay bộ chặn quảng cáo cho khung hình đầu tiên; chiều
// cao thật được đo từ DOM (khay cao thêm khi có lời hỏi quyền) rồi báo backend.
const ADBLOCK_PANEL_MIN_H = 64;
// Thời gian giữ bảng lại cho animation thoát; phải khớp `panel-out`/`scrim-out`
// trong styles.css.
const PANEL_EXIT_MS = 140;

// Chỉ cần đúng phần App dùng để tô ngôi sao, gợi ý dấu trang và bỏ dấu trang.
interface Bookmark {
  id: number;
  title: string;
  url: string;
}

interface Suggestion {
  title: string;
  url: string;
  type: "calc" | "history" | "shortcut";
}

// Ghi chú gắn với URL đang mở; nội dung chỉ dùng cho tooltip của chip.
interface PageNote {
  url: string;
  content: string;
}

// Toolbar là webview tin cậy duy nhất được phép gọi IPC (capabilities/default.json).
export default function App() {
  useLang();
  const [state, setState] = useState<BrowserStatePayload>({
    tabs: [],
    activeTab: null,
    private: false,
    vertical: false,
    splitTab: null,
  });
  const [input, setInput] = useState("");
  const [editing, setEditing] = useState(false);
  const [panel, setPanel] = useState<PanelKind | null>(null);
  // Bảng nổi đang mở — Rust báo qua browser://panel. Bảng tự vẽ trong webview
  // riêng của nó; ở đây chỉ giữ để nút trên thanh công cụ sáng đúng bảng.
  const [soloPanel, setSoloPanel] = useState<PanelKind | null>(null);
  // Đang chạy animation đóng bảng (xem closePanel).
  const [panelLeaving, setPanelLeaving] = useState(false);
  // Hàng đợi lời hỏi quyền: mỗi lời đang chờ giữ một deferral phía WebView2,
  // nên không được phép mất nó — trả lời lần lượt, cái sau hiện sau cái trước.
  const [prompts, setPrompts] = useState<SitePrompt[]>([]);
  // Câu hỏi cho phép HTTP không mã hoá cho một origin. Chỉ một câu tại một thời
  // điểm: backend cũng chỉ giữ một yêu cầu đang chờ (xem navigation.rs).
  const [httpAsk, setHttpAsk] = useState<HttpAsk | null>(null);
  // Menu ⋮ cần hai giá trị này: hàng thu phóng và trang con cần mở.
  const [zoom, setZoom] = useState(100);
  const [settingsPage, setSettingsPage] = useState("");
  // Khiên chặn quảng cáo theo tab hiện hành. `blockedBaseline` là mốc trừ dần:
  // bộ đếm trong backend là TỔNG của cả phiên, không phải của riêng trang này.
  const [shieldOff, setShieldOff] = useState(false);
  const [shieldPanelOpen, setShieldPanelOpen] = useState(false);
  // Đo đáy thẻ bộ chặn quảng cáo để khay mở rộng vừa đúng, không che nội dung.
  const shieldPanelRef = useRef<HTMLElement | null>(null);
  const [adblockCounts, setAdblockCounts] = useState({ total: 0, page: 0 });
  // null: đang kiểm tra; false: phải chấp nhận điều khoản trước.
  const [termsOk, setTermsOk] = useState<boolean | null>(null);
  // null: đang đọc; false: chưa hoàn tất chào mừng lần đầu.
  const [onboarded, setOnboarded] = useState<boolean | null>(null);
  const [home, setHome] = useState(DEFAULT_HOME);
  const [starred, setStarred] = useState(false);
  // Chrome làm nhạt dải tab khi cửa sổ mất tiêu điểm.
  const [blurred, setBlurred] = useState(false);
  // Chế độ tập trung (Focus Mode): ẩn toàn bộ thanh công cụ, chỉ để lại webview và progress bar
  const [focusMode, setFocusMode] = useState(false);
  // Omnibox suggestions & quick calc
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [onlineSuggestions, setOnlineSuggestions] = useState<string[]>([]);
  const [onlineSuggestBusy, setOnlineSuggestBusy] = useState(false);
  const [calcResult, setCalcResult] = useState<string | null>(null);
  const [suggestIndex, setSuggestIndex] = useState(-1);
  // Ghi chú gắn URL: hiện chip trong omnibox khi mở lại trang đã có ghi chú.
  const [pageNote, setPageNote] = useState<PageNote | null>(null);
  // Bảng lệnh Ctrl+K.
  const [palette, setPalette] = useState(false);
  const [help, setHelp] = useState(false);
  // Bảng tiện ích (Base64/URL/JSON/mật khẩu/băm) — Ctrl+Shift+U.
  const [tools, setTools] = useState(false);
  const [viewer, setViewer] = useState(false);
  const [qrUrl, setQrUrl] = useState<string | null>(null);
  const [newTabLayout, setNewTabLayout] = useState<"blank" | "dashboard" | "focus">("dashboard");
  const [colorPicker, setColorPicker] = useState(false);
  const [findOpen, setFindOpen] = useState(false);
  const [showBookmarksBar, setShowBookmarksBar] = useState(true);
  // Menu chuột phải của tab. Không dùng menu mặc định của WebView2: menu đó của
  // trang (Lùi/Làm mới/Lưu thành/In/Kiểm tra), không có việc nào của tab.
  const [tabMenu, setTabMenu] = useState<{
    x: number;
    y: number;
    id: number;
  } | null>(null);
  const [readerOpen, setReaderOpen] = useState(false);
  const [readerUrl, setReaderUrl] = useState("");
  const [readerTitle, setReaderTitle] = useState("");
  const [startupUpdateVisible, setStartupUpdateVisible] = useState(false);
  // HTTPS-only: ép http:// thành https:// trước khi điều hướng.
  const [httpsOnly, setHttpsOnly] = useState(false);

  useEffect(() => {
    void cmd("terms_status")
      .then((s) => setTermsOk((s as { accepted: boolean }).accepted))
      .catch(() => setTermsOk(false));
    void cmd("settings_get", { key: "language" })
      .then((v) => {
        if (v === "vi" || v === "en") setLang(v as Lang);
      })
      .catch(() => undefined);
    void cmd("settings_get", { key: "theme" })
      .then((v) => applyTheme(typeof v === "string" ? v : "system"))
      .catch(() => applyTheme("system"));
    void cmd("settings_get", { key: "accent" })
      .then((v) => applyAccent(typeof v === "string" ? v : "default"))
      .catch(() => undefined);
    void cmd("settings_get", { key: "radius" })
      .then((v) => applyRadius(typeof v === "string" ? v : "default"))
      .catch(() => undefined);
    void cmd("settings_get", { key: "reduceMotion" })
      .then((v) => applyMotion(v === "1"))
      .catch(() => undefined);
    void cmd("settings_get", { key: "homeUrl" })
      .then((v) => {
        if (typeof v === "string" && v) setHome(v);
      })
      .catch(() => undefined);
    void cmd("settings_get", { key: "onboardingDone" })
      .then((v) => setOnboarded(v === "1"))
      // Không đọc được CSDL thì bỏ qua onboarding thay vì chặn người dùng.
      .catch(() => setOnboarded(true));
    void cmd("settings_get", { key: "newTabLayout" })
      .then((v) => {
        if (v === "blank" || v === "dashboard" || v === "focus") setNewTabLayout(v);
      })
      .catch(() => undefined);
    void cmd("settings_get", { key: "httpsOnly" })
      .then((v) => setHttpsOnly(v === "1"))
      .catch(() => undefined);
    loadZoom();
  }, []);

  const active: TabInfo | undefined = state.tabs.find((tb) => tb.id === state.activeTab);

  // Tab mới (about:blank) hiển thị trang tab mới ngay trong webview toolbar,
  // giống Chrome/Brave: ô tìm kiếm lớn, quick link, không cần trang mạng.
  const isNewTab = active != null && (active.url === "about:blank" || active.url === "");
  const showNewTab = isNewTab && panel == null;
  // Cài đặt là một tab thật (bytwina://settings) chứ không phải bảng nổi: đóng
  // tab là đóng Cài đặt, chuyển tab là rời Cài đặt.
  const settingsTabActive = active?.url === "bytwina://settings";

  // Thanh dấu trang chỉ hiện khi đang xem một trang thật (không phải tab mới,
  // không phải bảng nổi). Nó là một hàng riêng dưới navbar nên vùng nội dung
  // phải bắt đầu thấp hơn 34px; backend chỉnh theo lệnh "toolbar_extra".
  const bmBarVisible =
    showBookmarksBar && !showNewTab && panel == null && active != null;

  // Bộ chặn quảng cáo KHÔNG làm trang biến mất: nó mở thành "khay" dưới navbar,
  // webview toolbar cao thêm đúng chiều cao tấm thẻ và trang bị đẩy xuống dưới.
  // Trước đây nó nằm trong danh sách overlay nên ẩn webview nội dung → cửa sổ trắng.
  const [shieldBottom, setShieldBottom] = useState(0);

  useEffect(() => {
    const el = shieldPanelRef.current;
    if (!shieldPanelOpen || !el) {
      setShieldBottom(0);
      return;
    }
    // Khay là một hàng sát ngay dưới navbar (không còn hộp nổi), nên mép dưới
    // của nó chính là chỗ trang bắt đầu — không cộng thêm đệm.
    const measure = () => setShieldBottom(Math.ceil(el.getBoundingClientRect().bottom));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [shieldPanelOpen]);

  useEffect(() => {
    const bmExtra = bmBarVisible ? BOOKMARKS_BAR_H : 0;
    const panelExtra = shieldPanelOpen
      ? Math.max(ADBLOCK_PANEL_MIN_H, shieldBottom - TOOLBAR_BASE_H)
      : 0;
    const extra = Math.max(bmExtra, panelExtra);
    document.documentElement.style.setProperty(
      "--toolbar-h",
      `${TOOLBAR_BASE_H + extra}px`,
    );
    void cmd("toolbar_extra", { h: String(extra) }).catch(() => undefined);
  }, [bmBarVisible, shieldPanelOpen, shieldBottom]);

  // Đồng bộ ô địa chỉ khi tab chuyển trang, trừ khi người dùng đang gõ.
  // Tab mới hiện ô trống (như Chrome) thay vì chuỗi about:blank.
  useEffect(() => {
    if (!editing && active) setInput(active.url === "about:blank" ? "" : active.url);
  }, [active?.url, active?.id, editing]);

  useEffect(() => {
    const focus = () => setBlurred(false);
    const blur = () => setBlurred(true);
    // Chỉ theo dõi sự kiện: trong webview con, document.hasFocus() không phản ánh
    // tiêu điểm cửa sổ nên khởi tạo theo nó sẽ làm dải tab nhạt vĩnh viễn.
    window.addEventListener("focus", focus);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("focus", focus);
      window.removeEventListener("blur", blur);
    };
  }, []);

  // Ngôi sao sáng khi URL hiện hành đã có trong danh sách đã lưu.
  // panel là phụ thuộc để đọc lại sau khi bảng "Đã lưu" sửa/xóa bookmark.
  useEffect(() => {
    const url = active?.url;
    if (!url || url === "about:blank") {
      setStarred(false);
      return;
    }
    void cmd("bookmark_list")
      .then((list) => setStarred(((list as Bookmark[]) ?? []).some((b) => b.url === url)))
      .catch(() => setStarred(false));
  }, [active?.url, panel]);

  // Ghi chú gắn URL: đọc khi tab đổi trang. Chỉ nhận http(s) và bỏ qua khi
  // chính bảng ghi chú đang mở (tránh thẻ nổi che trình soạn thảo).
  useEffect(() => {
    const url = active?.url;
    if (
      !url ||
      url === "about:blank" ||
      !/^https?:/i.test(url) ||
      panel === "notes" ||
      soloPanel === "notes"
    ) {
      setPageNote(null);
      return;
    }
    let alive = true;
    void cmd("note_get", { url })
      .then((note) => {
        if (!alive) return;
        if (typeof note !== "string" || !note.trim()) {
          setPageNote(null);
          return;
        }
        setPageNote({ url, content: note });
      })
      .catch(() => {
        if (alive) setPageNote(null);
      });
    return () => {
      alive = false;
    };
  }, [active?.url, active?.id, panel]);

  // Omnibox: chờ 150ms sau lần gõ cuối rồi mới truy vấn, gộp lịch sử và dấu
  // trang, tối đa 8 gợi ý. Tính toán chạy qua parser riêng, không eval.
  useEffect(() => {
    if (!editing) return;
    const val = input.trim();
    setSuggestIndex(-1);
    if (!val) {
      setCalcResult(null);
      setSuggestions([]);
      return;
    }
    void (async () => {
      const result = await evaluateWithUnits(val);
      if (editing && input.trim() === val) setCalcResult(result);
    })();
    // Chuỗi trông như URL thì không cần gợi ý tìm kiếm.
    if (val.length < 2 || /^[a-z][a-z0-9+.-]*:\/\//i.test(val)) {
      setSuggestions([]);
      return;
    }
    let alive = true;
    const timer = setTimeout(() => {
      void Promise.all([
        cmd("history_search", { query: val }).catch(() => []),
        cmd("bookmark_list").catch(() => []),
      ])
        .then(([history, marks]) => {
          if (!alive) return;
          const merged: Suggestion[] = [];
          const seen = new Set<string>();
          const add = (title: string, url: string, type: Suggestion["type"]) => {
            if (merged.length >= 8 || !url || seen.has(url)) return;
            if (!/^https?:/i.test(url)) return;
            if (fuzzyScore(val, `${title} ${url}`) <= 0) return;
            seen.add(url);
            merged.push({ title: title || url, url, type });
          };
          for (const b of (marks as Bookmark[]) ?? []) add(b.title, b.url, "shortcut");
          for (const h of (history as Array<{ title: string; url: string }>) ?? [])
            add(h.title, h.url, "history");
          setSuggestions(merged);
        })
        .catch(() => {
          if (alive) setSuggestions([]);
        });
    }, 150);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [input, editing]);

  // Bảng nổi riêng mở/đóng: Rust báo tên bảng (null = đã đóng).
  useEffect(() => {
    const un = listen<{ kind?: string } | null>("browser://panel", (e) =>
      setSoloPanel(e.payload?.kind ? (e.payload.kind as PanelKind) : null),
    );
    return () => {
      un.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const un = listen<BrowserStatePayload>("browser://state", (e) => setState(e.payload));
    void cmd("state").then((s) => setState(s as BrowserStatePayload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  // bytwina://... bị chặn ngay trong lệnh navigate; Rust báo tên trang xuống đây để
  // toolbar mở bảng tương ứng. Không có protocol thật nào được đăng ký.
  useEffect(() => {
    const un = listen<string>("browser://page", (e) => {
      if (e.payload === "newtab") void cmd("new_tab");
      // Trang nội bộ mở thành tab thật, không phải bảng nổi nữa.
      else if (e.payload === "settings") openSettingsPage("");
      else openPanel(e.payload as PanelKind);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  // WebView2 xin quyền (camera, micro, vị trí, thông báo, clipboard): Rust chỉ gửi
  // thông báo, quyết định là của người dùng ở đây.
  useEffect(() => {
    const un = listen<SitePrompt>("browser://permission", (e) => {
      setPrompts((list) => (list.some((p) => p.id === e.payload.id) ? list : [...list, e.payload]));
      // Thông báo quyền nằm trong bong bóng thông tin trang: mở sẵn để người
      // dùng thấy ngay lời hỏi thay vì phải tự đoán bấm vào đâu.
      setShieldPanelOpen(true);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Trang HTTP không mã hoá ngoài localhost: Rust chặn lần tải và hỏi một lần cho
  // mỗi origin, nhớ được nếu người dùng chọn (ADR-018).
  useEffect(() => {
    const un = listen<HttpAsk>("browser://http", (e) => setHttpAsk(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  // popup_drain chỉ có tác dụng khi webview nội dung xin mở cửa sổ mới;
  // backend không thể báo sự kiện cho toolbar nên polled theo chu kỳ ngắn.
  useEffect(() => {
    const id = setInterval(() => {
      void cmd("popup_drain")
        .then((res) => {
          const urls = (res as { urls?: string[] } | null)?.urls ?? [];
          if (urls.length > 0) void cmd("state").then((s) => setState(s as BrowserStatePayload));
        })
        .catch(() => undefined);
    }, 1500);
    return () => clearInterval(id);
  }, []);

  // Ctrl+K mở/đóng bảng lệnh. Bắt ở capture để không bị ô địa chỉ nuốt phím.
  useEffect(() => {
    const onK = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        e.stopPropagation();
        setPalette((v) => !v);
      }
    };
    window.addEventListener("keydown", onK, { capture: true });
    return () => window.removeEventListener("keydown", onK, { capture: true });
  }, []);

  // Phím tắt của ứng dụng.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      
      // Ctrl+T: Mở tab mới
      if (mod && e.key.toLowerCase() === "t" && !e.shiftKey) {
        e.preventDefault();
        e.stopPropagation();
        newTab();
      } 
      // Ctrl+W: Đóng tab hiện tại
      else if (mod && e.key.toLowerCase() === "w") {
        e.preventDefault();
        e.stopPropagation();
        if (active) closeTracked(active);
      }
      // Ctrl+L hoặc Alt+D hoặc F6: Chọn thanh địa chỉ
      else if ((mod && e.key.toLowerCase() === "l") || (e.altKey && e.key.toLowerCase() === "d") || e.key === "F6") {
        e.preventDefault();
        e.stopPropagation();
        setEditing(true);
        const addr = document.getElementById("address") as HTMLInputElement | null;
        if (addr) {
          addr.focus();
          addr.select();
        }
      } 
      // F5 hoặc Ctrl+R: Tải lại trang
      else if (e.key === "F5" || (mod && e.key.toLowerCase() === "r" && !e.shiftKey)) {
        e.preventDefault();
        e.stopPropagation();
        void cmd("reload");
      } 
      // Ctrl+F5 hoặc Ctrl+Shift+R: Tải lại trang bỏ qua cache
      else if ((e.ctrlKey && e.key === "F5") || (mod && e.shiftKey && e.key.toLowerCase() === "r")) {
        e.preventDefault();
        e.stopPropagation();
        void cmd("reload");
      }
      // Ctrl+Shift+N: Mở/tắt duyệt web riêng tư
      else if (mod && e.shiftKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        void cmd("private_set", { on: state.private ? "0" : "1" });
      } 
      // Ctrl+Shift+O: Mở dấu trang
      else if (mod && e.shiftKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        openPanel("bookmarks");
      } 
      // Ctrl+J: Mở danh sách tải xuống
      else if (mod && e.key.toLowerCase() === "j") {
        e.preventDefault();
        openPanel("downloads");
      } 
      // Ctrl+H: Mở lịch sử duyệt web
      else if (mod && e.key.toLowerCase() === "h") {
        e.preventDefault();
        openPanel("history");
      } 
      // Ctrl+D: Thêm dấu trang
      else if (mod && e.key.toLowerCase() === "d" && !e.altKey) {
        e.preventDefault();
        bookmarkCurrent();
      } 
      // Ctrl+Shift+Del: Xóa dữ liệu duyệt web (mở cài đặt quyền riêng tư)
      else if (mod && e.shiftKey && (e.code === "Delete" || e.key === "Delete")) {
        e.preventDefault();
        openSettingsPage("settings-privacy");
      } 
      // Ctrl+1 đến Ctrl+8: Nhảy đến tab 1 -> 8
      else if (mod && !e.shiftKey && !e.altKey && /^[1-8]$/.test(e.key)) {
        e.preventDefault();
        const tabIndex = parseInt(e.key, 10) - 1;
        if (state.tabs[tabIndex]) {
          void cmd("activate_tab", { id: String(state.tabs[tabIndex].id) });
        }
      }
      // Ctrl+9: Nhảy đến tab cuối cùng
      else if (mod && !e.shiftKey && !e.altKey && e.key === "9") {
        e.preventDefault();
        if (state.tabs.length > 0) {
          const lastTab = state.tabs[state.tabs.length - 1];
          void cmd("activate_tab", { id: String(lastTab.id) });
        }
      }
      // Ctrl+Tab / Ctrl+Shift+Tab: Chuyển tab tiếp theo / trước đó
      else if (mod && e.key === "Tab") {
        e.preventDefault();
        void cycle(state, e.shiftKey ? -1 : 1);
      } 
      // Ctrl+Shift+T: Mở lại tab vừa đóng (danh sách nhớ nằm ở Rust).
      else if (mod && e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        void cmd("reopen_tab").catch(() => undefined);
      }
      // Ctrl+PageUp / Ctrl+PageDown: Chuyển tab trước / sau
      else if (mod && (e.key === "PageUp" || e.key === "PageDown")) {
        e.preventDefault();
        void cycle(state, e.key === "PageUp" ? -1 : 1);
      }
      // Ctrl+= / Ctrl+- / Ctrl+0: Phóng to, thu nhỏ, đặt lại 100%
      else if (mod && (e.key === "=" || e.key === "+" || e.key === "-" || e.key === "0")) {
        e.preventDefault();
        if (e.key === "0") applyZoom(100);
        else {
          const dir = e.key === "-" ? -1 : 1;
          const steps = ZOOM_STEPS;
          if (dir > 0) {
            const next = steps.find((z) => z > zoom);
            if (next) applyZoom(next);
          } else {
            const prev = [...steps].reverse().find((z) => z < zoom);
            if (prev) applyZoom(prev);
          }
        }
      }
      // F11: Toàn màn hình
      else if (e.key === "F11") {
        e.preventDefault();
        void cmd("fullscreen_toggle").catch(() => undefined);
      }
      // Ctrl+Q: Thoát trình duyệt
      else if (mod && e.key.toLowerCase() === "q") {
        e.preventDefault();
        void cmd("exit").catch(() => undefined);
      } 
      // Alt+Left: Quay lại
      else if (e.altKey && e.key === "ArrowLeft") {
        e.preventDefault();
        void cmd("back");
      } 
      // Alt+Right: Tiến tới
      else if (e.altKey && e.key === "ArrowRight") {
        e.preventDefault();
        void cmd("forward");
      } 
      // Ctrl+Shift+F: Bật/tắt Chế độ tập trung (Focus Mode) — tránh tranh chấp với F11 Fullscreen của Windows
      else if (mod && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        e.stopPropagation();
        toggleFocusMode();
      }
      // Alt+Home: Về trang chủ
      else if (e.altKey && e.key === "Home") {
        e.preventDefault();
        if (active) void cmd("navigate", { id: String(active.id), input: home });
      }
      // Ctrl+O: xem tệp trên máy (ảnh, văn bản/code, Markdown, PDF)
      else if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        setViewer(true);
      }
      // Ctrl+Shift+Q: mã QR cho trang hiện tại
      else if (mod && e.shiftKey && e.key.toLowerCase() === "q") {
        e.preventDefault();
        if (active?.url) setQrUrl(active.url);
      }
      // Ctrl+Shift+C: Color Picker
      else if (mod && e.shiftKey && e.key.toLowerCase() === "c") {
        e.preventDefault();
        setColorPicker(true);
      }
      // Ctrl+F: Tìm trong trang
      else if (mod && e.key.toLowerCase() === "f" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        e.stopPropagation();
        if (active) {
          setFindOpen(true);
        }
      }
      // F9: Chế độ đọc (Reader Mode) — như Edge. Trước đây chế độ đọc dùng
      // Ctrl+Shift+R nhưng nhánh "tải lại bỏ bộ nhớ đệm" ở trên đã bắt tổ hợp đó
      // trước, nên phím này chưa bao giờ mở chế độ đọc.
      else if (e.key === "F9") {
        e.preventDefault();
        e.stopPropagation();
        if (active && /^https?:/i.test(active.url)) {
          setReaderUrl(active.url);
          setReaderTitle(active.title || active.url);
          setReaderOpen(true);
        }
      }
      // Ctrl+P: In trang hiện tại
      else if (mod && e.key.toLowerCase() === "p" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        e.stopPropagation();
        if (active) void cmd("webview_print", { id: String(active.id) }).catch(() => undefined);
      }
      // Ctrl+S: Lưu trang hiện tại dưới dạng HTML
      else if (mod && e.key.toLowerCase() === "s" && !e.shiftKey && !e.altKey && !editing) {
        e.preventDefault();
        e.stopPropagation();
        if (active) void cmd("webview_save", { id: String(active.id) }).catch(() => undefined);
      }
      // Ctrl+N: Cửa sổ mới
      else if (mod && e.key.toLowerCase() === "n" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        e.stopPropagation();
        void cmd("new_window").catch(() => undefined);
      }
      // Ctrl+Shift+B: Hiện/ẩn thanh dấu trang
      else if (mod && e.shiftKey && e.key.toLowerCase() === "b") {
        e.preventDefault();
        e.stopPropagation();
        setShowBookmarksBar((v) => !v);
      }
      // F3: Tìm kết quả tiếp theo trong trang
      else if (!mod && e.key === "F3") {
        e.preventDefault();
        e.stopPropagation();
        if (findOpen && active) void cmd("webview_find_next", { id: String(active.id), forward: true }).catch(() => undefined);
      }
      // Shift+F3: Tìm kết quả trước đó trong trang
      else if (!mod && e.shiftKey && e.key === "F3") {
        e.preventDefault();
        e.stopPropagation();
        if (findOpen && active) void cmd("webview_find_next", { id: String(active.id), forward: false }).catch(() => undefined);
      }
      // Ctrl+Shift+D: Đánh dấu tất cả tab đang mở
      else if (mod && e.shiftKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        e.stopPropagation();
        void bookmarkAllTabs();
      }
      // F12 / Ctrl+Shift+I: Mở DevTools
      else if (e.key === "F12" || (mod && e.shiftKey && e.key.toLowerCase() === "i")) {
        e.preventDefault();
        e.stopPropagation();
        if (active) void cmd("webview_devtools", { id: String(active.id) }).catch(() => undefined);
      }
      // Ctrl+Shift+J: Mở Console
      else if (mod && e.shiftKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        e.stopPropagation();
        if (active) void cmd("webview_console", { id: String(active.id) }).catch(() => undefined);
      }
      // Ctrl+U: Xem mã nguồn trang
      else if (mod && e.key.toLowerCase() === "u" && !e.shiftKey && !e.altKey && !editing) {
        e.preventDefault();
        e.stopPropagation();
        if (active) void cmd("webview_view_source", { id: String(active.id) }).catch(() => undefined);
      }
      // Ctrl+\\: Chia màn hình với tab kế bên. Bản cũ gửi chính tab đang hoạt
      // động nên backend luôn từ chối ("tab đang hoạt động không thể là ô phải")
      // và lời gọi thất bại trong im lặng — bấm không thấy gì xảy ra.
      else if (mod && e.key === "\\") {
        e.preventDefault();
        e.stopPropagation();
        if (state.splitTab != null) {
          void cmd("split_set", { id: "" }).catch(() => undefined);
        } else if (active) {
          const ids = state.tabs.map((tb) => tb.id);
          const at = ids.indexOf(active.id);
          const order =
            at >= 0
              ? [...ids.slice(at + 1), ...ids.slice(0, at + 1)]
              : [...ids];
          const next = order.find((id) => id !== active.id);
          // Chỉ một tab: không có gì để chia, giữ nguyên bố cục.
          if (next != null) {
            void cmd("split_set", { id: String(next) }).catch(() => undefined);
          }
        }
      }
      // F1 hoặc Ctrl+/: Bảng phím tắt
      else if (e.key === "F1" || (mod && e.key === "/")) {
        e.preventDefault();
        setHelp((v) => !v);
      }
      // Ctrl+Shift+U: Bảng tiện ích (Ctrl+U đã là "xem mã nguồn").
      else if (mod && e.shiftKey && e.key.toLowerCase() === "u") {
        e.preventDefault();
        setTools((v) => !v);
      }
      // Escape: Đóng bảng phím tắt, panel, QR, Color Picker, FindBar, Reader, hoặc dừng tải
      else if (e.key === "Escape") {
        if (tabMenu) setTabMenu(null);
        else if (tools) setTools(false);
        else if (help) setHelp(false);
        else if (viewer) setViewer(false);
        else if (qrUrl) setQrUrl(null);
        else if (colorPicker) setColorPicker(false);
        else if (findOpen) setFindOpen(false);
        else if (readerOpen) setReaderOpen(false);
        else if (panel) closePanel();
        else void cmd("stop");
      }
    };
    // Dùng capture: true để bắt phím tắt trước các phần tử con
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [state, panel, active, home, zoom, help, viewer, tabMenu]);

  // Phím tắt bắt từ trang nội dung (Rust chuyển qua browser://key): phát lại như keydown
  // của chính thanh công cụ để mọi nhánh ở trên xử lý giống nhau.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void listen<{
      key: string;
      code: string;
      ctrlKey: boolean;
      metaKey: boolean;
      shiftKey: boolean;
      altKey: boolean;
    }>("browser://key", (ev) => {
      const p = ev.payload;
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: p.key,
          code: p.code,
          ctrlKey: p.ctrlKey,
          metaKey: p.metaKey,
          shiftKey: p.shiftKey,
          altKey: p.altKey,
          bubbles: true,
          cancelable: true,
        }),
      );
      // Ô địa chỉ nằm trong webview toolbar: đặt focus DOM xong vẫn phải chuyển
      // focus hệ điều hành sang toolbar thì mới gõ được. Chỉ hai phím này cần,
      // các phím còn lại tự chuyển focus về webview nội dung qua lệnh của chúng.
      const key = p.key.toLowerCase();
      if (key === "l" || p.key === "F6") void cmd("toolbar_focus").catch(() => undefined);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Bảng nổi và trang tab mới nằm trong webview thanh công cụ: mở chúng thì nới
  // webview này phủ toàn cửa sổ và ẩn webview nội dung, đóng thì trả bố cục cũ.
  const overlay =
    panel != null ||
    showNewTab ||
    settingsTabActive ||
    palette ||
    help ||
    viewer ||
    qrUrl ||
    colorPicker ||
    findOpen ||
    tools ||
    readerOpen ||
    httpAsk != null ||
    startupUpdateVisible;
  useEffect(() => {
    void cmd("panel_open", { on: overlay ? "1" : "0" }).catch(() => undefined);
    // Bảng mở thì focus phải nằm ở thanh công cụ (webview nội dung đã bị ẩn), để Esc đóng được bảng.
    if (overlay) void cmd("toolbar_focus").catch(() => undefined);
  }, [overlay]);

  const go = () => {
    if (active == null) return;
    setEditing(false);
    // bytwina://... không có thật bị từ chối ở backend: giữ lại ô địa chỉ, không log lỗi.
    void cmd("navigate", { id: String(active.id), input: withHttpsOnly(input, httpsOnly) }).catch(() => undefined);
  };

  // Gợi ý từ mạng qua DuckDuckGo API (chỉ khi không có kết quả local đủ tốt).
  const fetchSuggestions = async (query: string) => {
    setOnlineSuggestBusy(true);
    try {
      const res = await fetch(
        `https://duckduckgo.com/ac/?q=${encodeURIComponent(query)}&kl=vi-vn`,
        { signal: AbortSignal.timeout(3000) },
      );
      const data = await res.json();
      if (Array.isArray(data)) {
        setOnlineSuggestions(data.map((d: any) => d.phrase ?? d).filter(Boolean));
      } else {
        setOnlineSuggestions([]);
      }
    } catch {
      setOnlineSuggestions([]);
    } finally {
      setOnlineSuggestBusy(false);
    }
  };

  const openSuggestion = (s: Suggestion) => {
    setInput(s.url);
    if (active) void cmd("navigate", { id: String(active.id), input: s.url }).catch(() => undefined);
  };

  // Đồng bộ trạng thái bật/tắt cho host của tab hiện hành.
  useEffect(() => {
    const host = hostOf(active?.url ?? "");
    if (!host) {
      setShieldOff(false);
      return;
    }
    void cmd("adblock_status")
      .then((s) => {
        const st = (s ?? {}) as { disabledSites?: string[] };
        setShieldOff((st.disabledSites ?? []).some((h) => h.toLowerCase() === host));
      })
      .catch(() => undefined);
  }, [active?.id, active?.url]);

  // Cập nhật bộ đếm cho tab đang xem; backend reset page count ở mỗi lần điều hướng.
  useEffect(() => {
    if (state.activeTab == null) {
      setAdblockCounts({ total: 0, page: 0 });
      return;
    }
    let disposed = false;
    const refresh = () => {
      void cmd("adblock_counts", { label: `tab-${state.activeTab}` })
        .then((value) => {
          if (disposed) return;
          const counts = (value ?? {}) as { total?: number; page?: number };
          setAdblockCounts({ total: counts.total ?? 0, page: counts.page ?? 0 });
        })
        .catch(() => undefined);
    };
    refresh();
    const timer = window.setInterval(refresh, 1000);
    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }, [state.activeTab]);

  useEffect(() => {
    setShieldPanelOpen(false);
  }, [active?.id, active?.url]);

  useEffect(() => {
    if (!shieldPanelOpen) return;
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setShieldPanelOpen(false);
    };
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, [shieldPanelOpen]);

  const toggleShield = () => {
    const host = hostOf(active?.url ?? "");
    if (!host) return;
    const next = !shieldOff;
    setShieldOff(next);
    void cmd("adblock_site", { host, on: next ? "1" : "0" }).catch(() => setShieldOff(!next));
  };

  const toggleFocusMode = () => {
    const next = !focusMode;
    setFocusMode(next);
    void cmd("focus_mode_set", { on: next ? "1" : "0" });
  };

  const toggle = (kind: PanelKind) => {
    // Bảng nổi riêng: Rust tự đóng khi bấm lại đúng bảng đang mở.
    if (kind !== "menu") {
      if (panel != null) setPanel(null);
      void cmd("panel_show", { kind }).catch(() => undefined);
      return;
    }
    if (panel === kind) closePanel();
    else openPanel(kind);
  };

  const loadZoom = () => {
    void cmd("settings_get", { key: "zoom" })
      .then((v) => {
        const percent = Number(v);
        if (Number.isFinite(percent) && percent > 0) setZoom(percent);
      })
      .catch(() => undefined);
  };

  // Đóng bảng có animation thoát: giữ DOM thêm PANEL_EXIT_MS rồi mới bỏ, nếu không
  // bảng biến mất ngay trong khi lúc mở lại trượt vào.
  const closeTimer = useRef<number | null>(null);
  const cancelClose = () => {
    if (closeTimer.current != null) {
      window.clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
    setPanelLeaving(false);
  };
  const closePanel = () => {
    setPanelLeaving(true);
    if (closeTimer.current != null) return;
    closeTimer.current = window.setTimeout(() => {
      closeTimer.current = null;
      setPanel(null);
      setPanelLeaving(false);
    }, PANEL_EXIT_MS);
  };
  const openPanel = (kind: PanelKind) => {
    cancelClose();
    setSettingsPage("");
    // Menu ⋮ vẫn vẽ trong webview toolbar: nó cần hành động sống của App và
    // bám vào nút trên thanh công cụ.
    if (kind === "menu") {
      // Hàng thu phóng phải đúng số đang chạy: người dùng có thể đổi ở Cài đặt.
      loadZoom();
      setPanel(kind);
      return;
    }
    // Bảng danh sách: webview nổi riêng (browser::show_panel) — trang phía sau
    // vẫn hiện, không bị ẩn hay làm tối như lớp phủ toàn cửa sổ.
    if (panel != null) setPanel(null);
    void cmd("panel_show", { kind }).catch(() => undefined);
  };

  const newTab = () => {
    void cmd("new_tab").then(() => {
      setInput("");
      setEditing(true);
      (document.getElementById("address") as HTMLInputElement | null)?.focus();
    });
  };

  // Một nút, hai chiều: chưa lưu thì thêm, đã lưu thì bỏ. Trước đây hàm này
  // thoát ngay khi đã có dấu trang nên bấm lại ngôi sao không có phản hồi.
  const bookmarkCurrent = () => {
    if (!active || !active.url || active.url === "about:blank") return;
    const url = active.url;
    if (starred) {
      void cmd("bookmark_list")
        .then((list) => {
          const hit = ((list as Bookmark[]) ?? []).find((b) => b.url === url);
          if (!hit) {
            setStarred(false);
            return null;
          }
          return cmd("bookmark_remove", { id: String(hit.id) }).then(() => setStarred(false));
        })
        .catch(() => undefined);
      return;
    }
    void cmd("bookmark_add", { title: active.title || url, url, folder: "" })
      .then(() => setStarred(true))
      .catch(() => setStarred(false));
  };

  // Đánh dấu tất cả tab đang mở (Ctrl+Shift+D).
  const bookmarkAllTabs = async () => {
    for (const tb of state.tabs) {
      if (!tb.url || tb.url === "about:blank" || tb.url === "") continue;
      try {
        await cmd("bookmark_add", { title: tb.title || tb.url, url: tb.url, folder: "" });
      } catch {
        // Bỏ qua lỗi (ví dụ dấu trang đã có) rồi tiếp tục tab tiếp theo.
      }
    }
  };

  const closeTracked = (tb: (typeof state.tabs)[number]) => {
    void cmd("close_tab", { id: String(tb.id) });
  };

  const applyZoom = (percent: number) => {
    setZoom(percent);
    void cmd("zoom_set", { percent: String(percent) }).catch(() => undefined);
  };

  const openSettingsPage = (page: string) => {
    setSettingsPage(page);
    // Backend mở tab bytwina://settings (hoặc chuyển tới tab đã có), không mở trùng.
    void cmd("open_internal", { page: "settings" }).catch(() => undefined);
  };

  const closeSettings = () => {
    const tab = state.tabs.find((tb) => tb.url === "bytwina://settings");
    if (tab) void cmd("close_tab", { id: String(tab.id) });
    else closePanel();
  };

  const toggleSettings = () => {
    const tab = state.tabs.find((tb) => tb.url === "bytwina://settings");
    if (tab && state.activeTab === tab.id) closeSettings();
    else openSettingsPage("");
  };

  // Thực hiện lệnh từ bảng Ctrl+K; dùng lại đúng các hàm mà phím tắt và menu đang gọi.
  const runAction = (action: PaletteAction) => {
    switch (action) {
      case "newTab":
        newTab();
        break;
      case "closeTab":
        if (active) void cmd("close_tab", { id: String(active.id) });
        break;
      case "togglePrivate":
        void cmd("private_set", { on: state.private ? "0" : "1" });
        break;
      case "bookmark":
        bookmarkCurrent();
        break;
      case "settings":
        openSettingsPage("");
        break;
      case "history":
      case "bookmarks":
      case "downloads":
        openPanel(action);
        break;
      case "toggleVertical":
        void cmd("tab_layout", { layout: state.vertical ? "horizontal" : "vertical" }).catch(
          () => undefined,
        );
        break;
      case "reload":
        void cmd("reload");
        break;
      case "tools":
        setTools(true);
        break;
    }
  };

  if (termsOk === null || onboarded === null) return null;
  if (termsOk === false) {
    return (
      <div className="terms-screen">
        <div className="terms-card">
          <div className="terms-head">
            <div className="terms-logo">
              <img src="/brand-mark.png" alt="" />
            </div>
            <h1>{t("terms.title")}</h1>
          </div>
          <div className="terms-scroll">
            {TERMS_SECTIONS.map((sec) => (
              <section key={sec.title}>
                <strong>{sec.title}</strong>
                <p>{sec.body}</p>
              </section>
            ))}
          </div>
          <div className="terms-actions">
            <button className="btn" onClick={() => void cmd("terms_decline")}>
              {t("terms.decline")}
            </button>
            <button
              className="btn primary"
              onClick={() =>
                void cmd("terms_accept").then(() => {
                  setTermsOk(true);
                  return cmd("state").then((s) => setState(s as BrowserStatePayload));
                })
              }
            >
              {t("terms.accept")}
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (onboarded === false) {
    return <Onboarding onDone={() => setOnboarded(true)} />;
  }

  return (
    <div
      className={`chrome${blurred ? " blurred" : ""}${state.vertical ? " vertical" : ""}${
        overlay ? " overlay" : ""
      }${focusMode ? " focus-mode" : ""}`}
    >
      <UpdateWelcome onOpenChange={setStartupUpdateVisible} />
      {focusMode && (
        <div className="focus-indicator" onClick={toggleFocusMode} title="Nhấn để thoát Chế độ tập trung (Ctrl+Shift+F)">
          <div className={`focus-progress${active?.loading ? " loading" : ""}`} />
        </div>
      )}
      <header className="tabbar">
        <div className={`brand${state.private ? " private" : ""}`} title="Bytwina Browser">
          <img src="/brand-mark.png" alt="" />
          <b>Bytwina</b>
        </div>
        {state.private && (
          <span className="private-pill">
            <GlassesIcon /> {t("app.private")}
          </span>
        )}
        <div className="tabs">
          {state.tabs.map((tb) => {
            const isActive = tb.id === state.activeTab;
            return (
              <div
                key={tb.id}
                className={[
                  "tab",
                  isActive ? "active" : "",
                  tb.pinned ? "pinned" : "",
                  tb.loading ? "tab-loading" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                onClick={() => void cmd("activate_tab", { id: String(tb.id) })}
                onAuxClick={(e) => {
                  if (e.button === 1) closeTracked(tb);
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setTabMenu({ x: e.clientX, y: e.clientY, id: tb.id });
                }}
                title={tb.url}
                role="tab"
                aria-selected={isActive}
                tabIndex={0}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    void cmd("activate_tab", { id: String(tb.id) });
                  }
                }}
              >
                <span
                  className={`tab-fav${isBlankTab(tb) ? " app-mark" : ""}`}
                  style={
                    isBlankTab(tb) ? undefined : { ["--fav" as string]: favColor(tb.url + tb.id) }
                  }
                >
                  {isBlankTab(tb) ? (
                    // Thẻ mới mang chính biểu tượng ứng dụng, thay cho ô chữ cái
                    // nhiều màu (mỗi tab một màu trông như trang web lạ).
                    <img className="tab-fav-app" src="/brand-mark.png" alt="" />
                  ) : tb.url ? (
                    <FaviconImg host={hostOf(tb.url)} />
                  ) : null}
                  {!isBlankTab(tb) && <span className="tab-fav-letter">{favLetter(tb)}</span>}
                </span>
                <span className="tab-label">{tabTitle(tb)}</span>
                {tb.group ? <span className="tab-group-dot" title={tb.group} /> : null}
                <button
                  className="tab-btn pin"
                  title={tb.pinned ? t("bar.unpin") : t("bar.pin")}
                  onClick={(e) => {
                    e.stopPropagation();
                    void cmd("pin_tab", { id: String(tb.id), on: tb.pinned ? "0" : "1" });
                  }}
                >
                  <PinIcon />
                </button>
                <button
                  className="tab-btn close"
                  title={t("panel.close")}
                  onClick={(e) => {
                    e.stopPropagation();
                    closeTracked(tb);
                  }}
                >
                  <CloseIcon />
                </button>
              </div>
            );
          })}
          <button
            className="tab-new"
            onClick={() => void cmd("new_tab")}
            title={`${t("bar.newTab")} (Ctrl+T)`}
          >
            <PlusIcon />
          </button>
        </div>
        {/* Chrome để rất ít nút trên dải tab; phần còn lại vào menu ⋮. */}
        <div className="tools">
          <button
            className={`icon-btn${panel === "tabs" || soloPanel === "tabs" ? " active" : ""}`}
            data-panel="tabs"
            title={t("bar.findTabs")}
            onClick={() => toggle("tabs")}
          >
            <GridIcon />
          </button>
          <button
            className={`icon-btn${panel === "menu" ? " active" : ""}`}
            data-panel="menu"
            title={t("bar.menu")}
            onClick={() => toggle("menu")}
          >
            <MoreIcon />
          </button>
        </div>
      </header>

      <div className="navbar">
        <div className="nav-group">
          <button
            className="icon-btn"
            disabled={!active?.canGoBack}
            onClick={() => void cmd("back")}
            title="Alt+←"
          >
            <ArrowLeftIcon />
          </button>
          <button
            className="icon-btn"
            disabled={!active?.canGoForward}
            onClick={() => void cmd("forward")}
            title="Alt+→"
          >
            <ArrowRightIcon />
          </button>
          <button
            className="icon-btn"
            onClick={() => void cmd(active?.loading ? "stop" : "reload")}
            title="Ctrl+R / Esc"
          >
            {active?.loading ? <StopIcon /> : <ReloadIcon />}
          </button>
        </div>

        <div className="omnibox">
          <span className={`omni-icon${isSecure(active?.url) ? " secure" : ""}`}>
            {isSecure(active?.url) ? <LockIcon /> : <GlobeIcon />}
          </span>
          <input
            id="address"
            value={input}
            placeholder={t("bar.address")}
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => {
              setInput(e.target.value);
              setEditing(true);
              // Gợi ý từ mạng (DuckDuckGo) nếu người dùng chưa chọn cài đặt tắt.
              const val = e.target.value.trim();
              if (val.length >= 2 && !/^[a-z][a-z0-9+.-]*:\/\//i.test(val)) {
                void fetchSuggestions(val);
              } else {
                setOnlineSuggestions([]);
              }
            }}
            onFocus={(e) => {
              setEditing(true);
              e.currentTarget.select();
            }}
            onBlur={() => {
              // Delay nhỏ để kịp click gợi ý
              setTimeout(() => {
                setEditing(false);
                setCalcResult(null);
                setSuggestions([]);
                setSuggestIndex(-1);
              }, 200);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" && suggestions.length > 0) {
                e.preventDefault();
                setSuggestIndex((i) => (i + 1) % suggestions.length);
                return;
              }
              if (e.key === "ArrowUp" && suggestions.length > 0) {
                e.preventDefault();
                setSuggestIndex((i) => (i <= 0 ? suggestions.length - 1 : i - 1));
                return;
              }
              if (e.key === "Enter") {
                const picked = suggestIndex >= 0 ? suggestions[suggestIndex] : null;
                setEditing(false);
                setCalcResult(null);
                setSuggestions([]);
                setSuggestIndex(-1);
                if (picked) openSuggestion(picked);
                else if ((e.ctrlKey || e.metaKey) && input.trim() && active) {
                  // Ctrl+Enter: "abc" → https://www.abc.com
                  const host = input.trim().replace(/^https?:\/\//, "").replace(/\/.*$/, "");
                  void cmd("navigate", { id: String(active.id), input: `https://www.${host}.com` }).catch(() => undefined);
                  setEditing(false);
                }
                else go();
              }
              if (e.key === "Escape") {
                setEditing(false);
                setCalcResult(null);
                setSuggestions([]);
                setSuggestIndex(-1);
              }
            }}
          />
          {/* Chỉ hiện khi đã thu phóng: bấm để về 100%, giống Chrome. */}
          {zoom !== 100 && (
            <button
              type="button"
              className="omni-chip zoom"
              title={`${t("menu.zoom")}: ${zoom}% · 100%`}
              onClick={() => applyZoom(100)}
            >
              {zoom}%
            </button>
          )}
          <button
            type="button"
            className="omni-chip copy-url"
            title={t("omnibox.copyUrl")}
            onClick={() => {
              const u = active ? active.url : input;
              const clean = stripTrackingParams(u);
              void navigator.clipboard?.writeText(clean).catch(() => undefined);
              setInput(clean);
            }}
          >
            <CopyIcon />
          </button>
          {editing && (calcResult || suggestions.length > 0 || onlineSuggestions.length > 0) && (
            <div className="omni-dropdown">
              {calcResult && (

                <div
                  className="omni-dropdown-item calc"
                  title="Bấm để sao chép kết quả"
                  onClick={() => {
                    void navigator.clipboard?.writeText(calcResult).catch(() => undefined);
                    setInput(calcResult);
                    setCalcResult(null);
                  }}
                >
                  <span className="omni-drop-type">🧮 Kết quả:</span>
                  <b>{calcResult}</b>
                </div>
              )}
              {suggestions.map((s, idx) => (
                <div
                  key={`${s.type}-${s.url}`}
                  className={`omni-dropdown-item${idx === suggestIndex ? " active" : ""}`}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    openSuggestion(s);
                    setEditing(false);
                    setSuggestions([]);
                    setSuggestIndex(-1);
                  }}
                >
                  <span className="omni-drop-title">{s.title}</span>
                  <span className="omni-drop-url">{s.url}</span>
                </div>
              ))}
              {onlineSuggestions.map((phrase, idx) => (
                <div
                  key={`online-${idx}`}
                  className={`omni-dropdown-item${idx === suggestIndex ? " active" : ""}`}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    setInput(phrase);
                    setEditing(false);
                    setOnlineSuggestions([]);
                    if (active) void cmd("navigate", { id: String(active.id), input: withHttpsOnly(phrase, httpsOnly) }).catch(() => undefined);
                  }}
                >
                  <span className="omni-drop-type">🔎 {t("omnibox.onlineSuggest")}</span>
                  <span className="omni-drop-title">{phrase}</span>
                </div>
              ))}
              {onlineSuggestBusy && (
                <div className="omni-dropdown-item" style={{ opacity: 0.6, fontSize: 11 }}>
                  Đang gợi ý…
                </div>
              )}
            </div>
          )}
          {/* Trang đã có ghi chú: chip trong omnibox, bấm để mở bảng ghi chú. */}
          {pageNote && pageNote.url === active?.url && (
            <button
              type="button"
              className="omni-chip note"
              title={`${t("note.cardTitle")}: ${pageNote.content.slice(0, 300)}`}
              onClick={() => openPanel("notes")}
            >
              <FileTextIcon />
              <span className="omni-note-label">{t("note.chip")}</span>
            </button>
          )}
          {/* Chrome đặt ngôi sao đánh dấu bên trong ô địa chỉ. */}
          <button
            type="button"
            className={`omni-chip${starred ? " on" : ""}`}
            title={t(starred ? "bar.unbookmark" : "bar.bookmark")}
            aria-pressed={starred}
            onClick={bookmarkCurrent}
          >
            <StarIcon />
          </button>
          <button
            type="button"
            className="omni-chip"
            title={t("bar.addReading")}
            onClick={() => {
              if (active) void cmd("reading_add", { title: active.title, url: active.url });
            }}
          >
            <BookmarkPlusIcon />
          </button>
          <button
            type="button"
            className={`omni-chip shield${shieldOff ? " off" : ""}${shieldPanelOpen ? " open" : ""}`}
            title={t("shield.panelTitle")}
            aria-label={`${t("shield.panelTitle")}: ${adblockCounts.page.toLocaleString()}`}
            aria-haspopup="dialog"
            aria-expanded={shieldPanelOpen}
            disabled={!hostOf(active?.url ?? "")}
            onClick={() => setShieldPanelOpen((open) => !open)}
          >
            <ShieldIcon />
            {/* Không hiện huy hiệu "0": Chrome chỉ gắn số khi thực sự có mục bị
                chặn, còn số 0 lúc nào cũng hiện làm icon nặng và rối. */}
            {(prompts.length > 0 || adblockCounts.page > 0) && (
              <span className="shield-count" aria-hidden="true">
                {prompts.length > 0
                  ? "!"
                  : adblockCounts.page > 999
                    ? "999+"
                    : adblockCounts.page.toLocaleString()}
              </span>
            )}
          </button>
          {active?.loading && <span className="omni-spinner" />}
        </div>

        <label className="group-field" title={t("bar.group")}>
          <TagIcon />
          <input
            placeholder={t("bar.group")}
            aria-label={t("bar.group")}
            key={active?.id}
            defaultValue={active?.group ?? ""}
            onKeyDown={(e) => {
              if (e.key === "Enter" && active)
                void cmd("set_group", {
                  id: String(active.id),
                  group: (e.target as HTMLInputElement).value,
                });
            }}
          />
        </label>

        <div className="nav-group">
          <button
            className={`icon-btn${state.splitTab != null ? " active" : ""}`}
            title={state.splitTab != null ? t("bar.splitOff") : t("bar.split")}
            onClick={() => {
              // Chưa chia: mở danh sách tab để chọn ô phải. Đang chia: tắt.
              if (state.splitTab != null) void cmd("split_set", { id: "" });
              else toggle("tabs");
            }}
          >
            <SplitIcon />
          </button>
          <button
            type="button"
            className="icon-btn"
            title={t("menu.passwords")}
            onClick={() => openSettingsPage("settings-privacy")}
          >
            <KeyIcon />
          </button>
          <button
            className="icon-btn"
            title={t("bar.home")}
            onClick={() => {
              if (active) void cmd("navigate", { id: String(active.id), input: home });
            }}
          >
            <HomeIcon />
          </button>
          <button
            className={`icon-btn${settingsTabActive ? " active" : ""}`}
            data-panel="settings"
            title={t("bar.settings")}
            onClick={toggleSettings}
          >
            <SettingsIcon />
          </button>
        </div>
      </div>

      {/* Thanh dấu trang: hàng riêng dưới navbar (Ctrl+Shift+B để ẩn/hiện). */}
      {/* Tab dọc: thanh công cụ chỉ rộng 260px và cao hết cửa sổ, nên hàng dấu
          trang nằm sau navbar sẽ bị cắt mất. Ẩn hẳn thay vì để dải trống. */}
      {bmBarVisible && !state.vertical && active && (
        <BookmarksBar
          onNavigate={(url) =>
            void cmd("navigate", { id: String(active.id), input: url }).catch(
              () => undefined,
            )
          }
        />
      )}

      {/* Khay chặn quảng cáo: một hàng riêng dưới navbar. Không phải lớp phủ —
          webview thanh công cụ cao thêm đúng chiều cao hàng này (đo từ DOM) và
          trang dịch xuống, nên bấm khiên không còn làm cả cửa sổ trắng. */}
      {shieldPanelOpen && (
        <section
          ref={shieldPanelRef}
          className="adblock-shelf"
          role="dialog"
          aria-label={t("shield.panelTitle")}
        >
          <div className="adblock-shelf-row">
          <span className="adblock-shelf-icon">
            <ShieldIcon />
          </span>
          <div className="adblock-shelf-title">
            <strong>{t("shield.panelTitle")}</strong>
            <small>
              {shieldOff ? t("shield.disabledStatus") : t("shield.enabledStatus")} ·{" "}
              {hostOf(active?.url ?? "")}
            </small>
          </div>
          <div className="adblock-shelf-stats">
            <span>
              <b aria-live="polite">{adblockCounts.page.toLocaleString()}</b>
              {t("shield.pageCount")}
            </span>
            <span>
              <b>{adblockCounts.total.toLocaleString()}</b>
              {t("shield.totalCount")}
            </span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={!shieldOff}
            aria-label={shieldOff ? t("shield.toggleOn") : t("shield.toggleOff")}
            className={`adblock-switch${shieldOff ? " off" : ""}`}
            onClick={toggleShield}
          >
            <span />
          </button>
          <button
            type="button"
            className="icon-btn"
            aria-label={t("shield.close")}
            onClick={() => setShieldPanelOpen(false)}
          >
            <CloseIcon />
          </button>
          </div>
          {prompts[0] && (
            <PermissionPrompt
              key={prompts[0].id}
              prompt={prompts[0]}
              onDone={() => {
                setPrompts((list) => list.slice(1));
                if (prompts.length <= 1) setShieldPanelOpen(false);
              }}
            />
          )}
        </section>
      )}

      {tabMenu &&
        state.tabs
          .filter((tb) => tb.id === tabMenu.id)
          .map((tb) => {
            const close = () => setTabMenu(null);
            return (
              <div
                key="tab-menu"
                className="ctx-backdrop"
                onMouseDown={close}
                onContextMenu={(e) => {
                  e.preventDefault();
                  close();
                }}
              >
                <div
                  className="ctx-menu"
                  role="menu"
                  aria-label={tabTitle(tb)}
                  style={{ left: tabMenu.x, top: tabMenu.y }}
                  onMouseDown={(e) => e.stopPropagation()}
                >
                  <button
                    type="button"
                    role="menuitem"
                    className="ctx-item"
                    onClick={() => {
                      close();
                      void cmd("activate_tab", { id: String(tb.id) }).catch(
                        () => undefined,
                      );
                    }}
                  >
                    {t("ctx.activate")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="ctx-item"
                    onClick={() => {
                      close();
                      void cmd("activate_tab", { id: String(tb.id) })
                        .then(() => cmd("reload"))
                        .catch(() => undefined);
                    }}
                  >
                    {t("ctx.reload")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="ctx-item"
                    onClick={() => {
                      close();
                      void cmd("new_tab", { url: tb.url }).catch(() => undefined);
                    }}
                  >
                    {t("ctx.duplicate")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="ctx-item"
                    onClick={() => {
                      close();
                      void cmd("pin_tab", {
                        id: String(tb.id),
                        on: tb.pinned ? "0" : "1",
                      }).catch(() => undefined);
                    }}
                  >
                    {tb.pinned ? t("ctx.unpin") : t("ctx.pin")}
                  </button>
                  <div className="ctx-sep" />
                  <button
                    type="button"
                    role="menuitem"
                    className="ctx-item"
                    onClick={() => {
                      close();
                      closeTracked(tb);
                    }}
                  >
                    {t("ctx.close")}
                  </button>
                  {state.tabs.length > 1 && (
                    <button
                      type="button"
                      role="menuitem"
                      className="ctx-item danger"
                      onClick={async () => {
                        close();
                        // Đóng lần lượt: gửi dồn nhiều lệnh cùng lúc thì thứ tự
                        // đóng không xác định và tab cuối có thể bị tạo lại.
                        const others = state.tabs.filter((t) => t.id !== tb.id);
                        for (const other of others) {
                          await cmd("close_tab", {
                            id: String(other.id),
                          }).catch(() => undefined);
                        }
                      }}
                    >
                      {t("ctx.closeOthers")}
                    </button>
                  )}
                </div>
              </div>
            );
          })}

      {showNewTab && (
        <NewTab
          privateMode={state.private}
          onNavigate={(value) => {
            // Backend tự phân biệt URL và từ khóa tìm kiếm (navigation::to_url_with).
            if (active) void cmd("navigate", { id: String(active.id), input: value });
          }}
          onOpenSettings={() => openSettingsPage("")}
          layout={newTabLayout}
        />
      )}

      {settingsTabActive && panel == null && (
        <Panel
          kind="settings"
          onClose={closeSettings}
          onOpen={(kind) => {
            setSettingsPage("");
            if (kind !== "settings") openPanel(kind);
          }}
          onNavigate={(url) => {
            // Điều hướng ngay trong tab Cài đặt: tab đổi URL và trang Cài đặt tự đóng.
            if (active) void cmd("navigate", { id: String(active.id), input: url });
          }}
          privateMode={state.private}
          onHomeChange={setHome}
          menu={{
            url: active?.url ?? "",
            title: active?.title ?? "",
            zoom,
            vertical: state.vertical,
            settingsPage,
            onNewTab: newTab,
            onOpenFile: () => setViewer(true),
            onOpenQRCode: () => active?.url && setQrUrl(active.url),
            onOpenColorPicker: () => setColorPicker(true),
            onOpenTools: () => setTools(true),
            onBookmark: bookmarkCurrent,
            onZoom: applyZoom,
            onVertical: (vertical) =>
              void cmd("tab_layout", { layout: vertical ? "vertical" : "horizontal" }).catch(
                () => undefined,
              ),
            onOpenSettings: openSettingsPage,
            onExit: () => void cmd("exit").catch(() => undefined),
            onCheckUpdate: async () => {
              const info = (await cmd("update_check")) as {
                version: string;
                current: string;
              } | null;
              if (!info) return t("menu.updateLatest");
              const ok = window.confirm(
                t("menu.updateFound")
                  .replace("{v}", info.version)
                  .replace("{c}", info.current),
              );
              if (ok) await cmd("update_install");
              return t("menu.updateInstalling");
            },
          }}
        />
      )}

      {panel != null && panel !== "settings" && (
        <div
          className={`scrim${panelLeaving ? " leaving" : ""}`}
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) closePanel();
          }}
        >
          <Panel
            kind={panel}
            onClose={closePanel}
            onOpen={(kind) => {
              // Từ bảng khác mở Cài đặt: đóng bảng rồi mở tab bytwina://settings.
              if (kind === "settings") {
                closePanel();
                openSettingsPage("");
              } else {
                openPanel(kind);
              }
            }}
            onNavigate={(url) => {
              closePanel();
              if (active) void cmd("navigate", { id: String(active.id), input: url });
            }}
            privateMode={state.private}
            onHomeChange={setHome}
            menu={{
              url: active?.url ?? "",
              title: active?.title ?? "",
              zoom,
              vertical: state.vertical,
              settingsPage,
              onNewTab: newTab,
              onOpenFile: () => setViewer(true),
              onOpenQRCode: () => active?.url && setQrUrl(active.url),
              onOpenColorPicker: () => setColorPicker(true),
              onOpenTools: () => setTools(true),
              onBookmark: bookmarkCurrent,
              onZoom: applyZoom,
              onVertical: (vertical) =>
                void cmd("tab_layout", { layout: vertical ? "vertical" : "horizontal" }).catch(
                  () => undefined,
                ),
              onOpenSettings: openSettingsPage,
              onExit: () => void cmd("exit").catch(() => undefined),
              onCheckUpdate: async () => {
                const info = (await cmd("update_check")) as {
                  version: string;
                  current: string;
                } | null;
                if (!info) return t("menu.updateLatest");
                const ok = window.confirm(
                  t("menu.updateFound")
                    .replace("{v}", info.version)
                    .replace("{c}", info.current),
                );
                if (ok) await cmd("update_install");
                return t("menu.updateInstalling");
              },
            }}
          />
        </div>
      )}


      {viewer && <FileViewer onClose={() => setViewer(false)} />}
      {qrUrl && <QRCodeView url={qrUrl} onClose={() => setQrUrl(null)} />}
      {colorPicker && <ColorPicker onClose={() => setColorPicker(false)} />}
      {findOpen && active && (
        <FindBar tabId={active.id} onClose={() => setFindOpen(false)} />
      )}
      {readerOpen && (
        <ReaderView
          url={readerUrl}
          title={readerTitle}
          onClose={() => setReaderOpen(false)}
        />
      )}
      <DownloadOverlay />
      <ShortcutHelp open={help} onClose={() => setHelp(false)} />
      <ToolsPanel open={tools} onClose={() => setTools(false)} />
      <CommandPalette
        open={palette}
        onClose={() => setPalette(false)}
        tabs={state.tabs}
        activeTabId={state.activeTab}
        privateMode={state.private}
        onActivateTab={(id) => void cmd("activate_tab", { id: String(id) })}
        onNavigate={(input) => {
          if (active) void cmd("navigate", { id: String(active.id), input }).catch(() => undefined);
        }}
        onAction={runAction}
      />
      {httpAsk && <HttpPrompt ask={httpAsk} onDone={() => setHttpAsk(null)} />}
      {prompts.length > 0 && !shieldPanelOpen && (
        <button
          type="button"
          className="perm-toast"
          onClick={() => setShieldPanelOpen(true)}
        >
          <ShieldIcon />
          <span>{t("perm.title")}</span>
        </button>
      )}
    </div>
  );
}

// Lọc tham số theo dõi khi sao chép URL (utm_*, fbclid, igclid, gclid, dclid, li_fat_id, mkt_tok, ...).
const TRACKING_PARAMS = new Set([
  "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
  "fbclid", "igclid", "gclid", "dclid", "li_fat_id", "mkt_tok",
  "mc_cid", "mc_eid", "_ga", "_gl", "ref", "src",
]);

function stripTrackingParams(url: string): string {
  try {
    const u = new URL(url);
    for (const p of TRACKING_PARAMS) u.searchParams.delete(p);
    return u.toString();
  } catch {
    return url;
  }
}

// Nếu bật HTTPS-only, đổi http:// thành https:// trước khi gửi lệnh điều hướng.
function withHttpsOnly(input: string, enabled: boolean): string {
  if (!enabled) return input;
  return input.replace(/^http:\/\//i, "https://");
}

// Lọc mờ cho gợi ý omnibox: khớp liền thì điểm cao, khớp theo thứ tự chữ cái
// vẫn nhận nhưng trừ dần theo khoảng cách. 0 nghĩa là không khớp.
function fuzzyScore(query: string, haystack: string): number {
  const q = query.toLowerCase().trim();
  const h = haystack.toLowerCase();
  if (!q) return 0;
  const direct = h.indexOf(q);
  if (direct >= 0) return 100 - Math.min(direct, 50);
  let qi = 0;
  let gaps = 0;
  let last = -1;
  for (let i = 0; i < h.length && qi < q.length; i += 1) {
    if (h[i] !== q[qi]) continue;
    if (last >= 0) gaps += i - last - 1;
    last = i;
    qi += 1;
  }
  return qi === q.length ? Math.max(1, 40 - gaps) : 0;
}

const ZOOM_STEPS = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500];

async function cycle(state: BrowserStatePayload, dir: number) {
  if (state.tabs.length === 0 || state.activeTab == null) return;
  const idx = state.tabs.findIndex((tb) => tb.id === state.activeTab);
  const next = state.tabs[(idx + dir + state.tabs.length) % state.tabs.length];
  await cmd("activate_tab", { id: String(next.id) });
}

function isSecure(url: string | undefined): boolean {
  return typeof url === "string" && url.startsWith("https://");
}

function tabTitle(tb: TabInfo): string {
  if (tb.url === "bytwina://settings") return t("bar.settings");
  if (tb.title && tb.title !== "about:blank" && tb.title !== "about:blank/") return tb.title;
  if (!tb.url || tb.url === "about:blank" || tb.url === "about:blank/" || tb.url === "bytwina://newtab") {
    return "Thẻ mới";
  }
  if (tb.pinned) return tb.label || "Thẻ mới";
  return hostOf(tb.url) || "Thẻ mới";
}

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

// Tab chưa nạp trang nào = thẻ mới: dùng biểu tượng ứng dụng thay chữ cái.
function isBlankTab(tb: TabInfo): boolean {
  return !tb.url || tb.url === "about:blank" || tb.url === "about:blank/";
}

function favLetter(tb: TabInfo): string {
  const host = hostOf(tb.url);
  const letter = (host || tb.title || "?").trim().charAt(0);
  return letter || "?";
}

// Màu ổn định theo URL để mỗi trang có "favicon" riêng mà không cần tải mạng.
// Sáng 40% để chữ trắng trên đó vẫn đủ tương phản.
function favColor(seed: string): string {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) hash = (hash * 31 + seed.charCodeAt(i)) % 360;
  return `hsl(${hash} 62% 40%)`;
}
