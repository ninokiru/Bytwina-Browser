import { useEffect, useRef, useState } from "react";
import { cmd } from "./tabs";
import { getLang } from "./i18n";
import { BookTextIcon, CloseIcon, MoonIcon, PauseIcon, PlayIcon, SunIcon } from "./Icons";
import "./ReaderView.css";

// Chế độ đọc (Reader Mode): trích xuất nội dung bài viết từ trang web,
// hiển thị sạch sẽ không quảng cáo, font to, nền kem/tốt.
// Dùng IPC `reader_extract` (Rust: reqwest fetch + dom_smoothie extract).

interface Props {
  url: string;
  title: string;
  onClose: () => void;
}

export default function ReaderView({ url, title, onClose }: Props) {
  const en = getLang() === "en";
  const [html, setHtml] = useState("");
  const [pageTitle, setPageTitle] = useState(title);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [fontSize, setFontSize] = useState(18);
  const [theme, setTheme] = useState<"sepia" | "light" | "dark">("sepia");
  const [speaking, setSpeaking] = useState(false);
  const [rate, setRate] = useState(1);
  const containerRef = useRef<HTMLDivElement>(null);

  // Đọc to bằng giọng có sẵn của Windows (Web Speech API, không tải mạng).
  // Chia bài thành đoạn ~240 ký tự: câu quá dài bị một số giọng đọc cắt cụt,
  // và chia đoạn cũng làm nút Dừng phản hồi nhanh hơn.
  const speakAt = (speed: number) => {
    if (!("speechSynthesis" in window)) return;
    const synth = window.speechSynthesis;
    synth.cancel();
    const text = (containerRef.current?.innerText ?? "").replace(/\s+/g, " ").trim();
    if (!text) return;
    const parts: string[] = [];
    let buf = "";
    for (const sentence of text.match(/[^.!?…]+[.!?…]*\s*/g) ?? [text]) {
      if ((buf + sentence).length > 240) {
        if (buf) parts.push(buf);
        buf = sentence;
      } else {
        buf += sentence;
      }
    }
    if (buf) parts.push(buf);
    parts.forEach((part, i) => {
      const utter = new SpeechSynthesisUtterance(part);
      utter.lang = en ? "en-US" : "vi-VN";
      utter.rate = speed;
      if (i === parts.length - 1) utter.onend = () => setSpeaking(false);
      utter.onerror = () => {
        if (i === parts.length - 1) setSpeaking(false);
      };
      synth.speak(utter);
    });
    setSpeaking(true);
  };

  const toggleSpeak = () => {
    if (!("speechSynthesis" in window)) return;
    if (speaking) {
      window.speechSynthesis.cancel();
      setSpeaking(false);
      return;
    }
    speakAt(rate);
  };

  // Rời chế độ đọc thì tắt giọng, tránh đọc tiếp trong nền.
  useEffect(() => {
    return () => {
      if ("speechSynthesis" in window) window.speechSynthesis.cancel();
    };
  }, []);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setError("");
    void (async () => {
      try {
        const res = (await cmd("reader_extract", { url })) as {
          html?: string;
          title?: string;
        };
        if (!alive) return;
        if (res.html) {
          setHtml(res.html);
          if (res.title) setPageTitle(res.title);
        } else {
          setError(en ? "Could not extract article." : "Không trích xuất được bài viết.");
        }
      } catch (e) {
        if (!alive) return;
        setError(
          en
            ? `Reader error: ${e instanceof Error ? e.message : String(e)}`
            : `Lỗi chế độ đọc: ${e instanceof Error ? e.message : String(e)}`,
        );
      } finally {
        if (alive) setLoading(false);
      }
    })();
    return () => {
      alive = false;
    };
  }, [url, en]);

  // Chủ đề gắn thẳng vào attribute: lúc mới mở, khung đang ở trạng thái
  // "đang trích xuất" (chưa có .rv-body mang ref) nên effect theo [theme] chạy
  // hụt và nền kem/tối không bao giờ được áp — trước đây ba nút chủ đề vô tác dụng.
  const changeFontSize = (delta: number) => {
    setFontSize((v) => Math.min(32, Math.max(14, v + delta)));
  };

  if (loading) {
    return (
      <div className="rv-scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
        <div className="rv-panel">
          <div className="rv-body">
            <div className="rv-loading">{en ? "Extracting article…" : "Đang trích xuất bài viết…"}</div>
          </div>
        </div>
      </div>
    );
  }

  if (error) {
    return (
      <div className="rv-scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
        <div className="rv-panel">
          <header className="rv-head">
            <h2>{pageTitle}</h2>
            <button className="rv-close" onClick={onClose} aria-label={en ? "Close" : "Đóng"}>
              <CloseIcon />
            </button>
          </header>
          <div className="rv-body">
            <div className="rv-error">{error}</div>
            <button className="rv-btn rv-btn-primary" onClick={onClose}>
              {en ? "Close" : "Đóng"}
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="rv-scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="rv-panel">
        <header className="rv-head">
          <h2>{pageTitle}</h2>
          <div className="rv-controls">
            <button
              className={`rv-btn${speaking ? " on" : ""}`}
              onClick={toggleSpeak}
              title={en ? "Read aloud" : "Đọc to"}
              aria-label={en ? "Read aloud" : "Đọc to"}
            >
              {speaking ? <PauseIcon /> : <PlayIcon />}
            </button>
            <select
              className="rv-rate"
              value={rate}
              title={en ? "Reading speed" : "Tốc độ đọc"}
              onChange={(e) => {
                const next = Number(e.target.value);
                setRate(next);
                // Đang đọc thì đổi tốc độ ngay, không bắt bấm lại.
                if (speaking) speakAt(next);
              }}
            >
              <option value={0.8}>0.8×</option>
              <option value={1}>1×</option>
              <option value={1.25}>1.25×</option>
              <option value={1.5}>1.5×</option>
              <option value={2}>2×</option>
            </select>
            <span className="rv-sep" />
            <button
              className={`rv-btn${theme === "sepia" ? " on" : ""}`}
              onClick={() => setTheme("sepia")}
              title={en ? "Sepia" : "Nền kem"}
            >
              <BookTextIcon />
            </button>
            <button
              className={`rv-btn${theme === "light" ? " on" : ""}`}
              onClick={() => setTheme("light")}
              title={en ? "Light" : "Sáng"}
            >
              <SunIcon />
            </button>
            <button
              className={`rv-btn${theme === "dark" ? " on" : ""}`}
              onClick={() => setTheme("dark")}
              title={en ? "Dark" : "Tối"}
            >
              <MoonIcon />
            </button>
            <button className="rv-btn" onClick={() => changeFontSize(-1)} title="A-">
              A⁻
            </button>
            <span className="rv-font-size">{fontSize}px</span>
            <button className="rv-btn" onClick={() => changeFontSize(1)} title="A+">
              A⁺
            </button>
            <button className="rv-close" onClick={onClose} aria-label={en ? "Close" : "Đóng"}>
              <CloseIcon />
            </button>
          </div>
        </header>
        <div className="rv-body" ref={containerRef} data-theme={theme}>
          <div
            className="rv-content"
            dangerouslySetInnerHTML={{ __html: html }}
          />
        </div>
        <footer className="rv-foot">
          <a href={url} target="_blank" rel="noopener noreferrer" className="rv-source">
            {en ? "Open original page" : "Mở trang gốc"}
          </a>
        </footer>
      </div>
    </div>
  );
}