import { useEffect, useState } from "react";
import { getLang } from "./i18n";
import "./ToolsPanel.css";

// Bảng tiện ích nhỏ: mọi phép tính chạy trong webview, không gửi nội dung đi đâu.
// Bố cục hai cột (vào — ra) như các bảng "Tools" của Vivaldi/Arc, nhưng chỉ dùng
// những API sẵn có: TextEncoder/TextDecoder, crypto.subtle, crypto.getRandomValues.

type Tool = "base64" | "url" | "json" | "password" | "hash";
type Lang = "vi" | "en";

const TOOLS: Tool[] = ["base64", "url", "json", "password", "hash"];

const TEXT = {
  vi: {
    title: "Tiện ích",
    close: "Đóng",
    hint: "Tất cả chạy ngay trên máy này — không gửi nội dung lên mạng.",
    tools: {
      base64: "Base64",
      url: "URL",
      json: "JSON",
      password: "Mật khẩu",
      hash: "Băm & UUID",
    } as Record<Tool, string>,
    source: "Nội dung",
    placeholder: "Dán hoặc gõ nội dung…",
    result: "Kết quả",
    copy: "Sao chép",
    copied: "Đã chép",
    encode: "Mã hoá",
    decode: "Giải mã",
    beautify: "Làm đẹp",
    minify: "Thu gọn",
    generate: "Tạo mật khẩu",
    length: "Độ dài",
    upper: "Chữ hoa A–Z",
    lower: "Chữ thường a–z",
    digits: "Chữ số 0–9",
    symbols: "Ký tự đặc biệt",
    sha: "Băm SHA-256",
    uuid: "Tạo UUID",
    noCharset: "Chọn ít nhất một loại ký tự.",
    badBase64: "Không giải mã được: chuỗi không phải Base64 hợp lệ.",
    badUrl: "Không giải mã được: chuỗi %… không hợp lệ.",
    badJson: "JSON không hợp lệ: ",
    empty: "Chưa có nội dung.",
    strength: ["Rất yếu", "Yếu", "Trung bình", "Mạnh", "Rất mạnh"],
  },
  en: {
    title: "Tools",
    close: "Close",
    hint: "Everything runs locally — nothing is sent anywhere.",
    tools: {
      base64: "Base64",
      url: "URL",
      json: "JSON",
      password: "Password",
      hash: "Hash & UUID",
    } as Record<Tool, string>,
    source: "Input",
    placeholder: "Paste or type something…",
    result: "Result",
    copy: "Copy",
    copied: "Copied",
    encode: "Encode",
    decode: "Decode",
    beautify: "Beautify",
    minify: "Minify",
    generate: "Generate",
    length: "Length",
    upper: "Uppercase A–Z",
    lower: "Lowercase a–z",
    digits: "Digits 0–9",
    symbols: "Symbols",
    sha: "SHA-256 hash",
    uuid: "New UUID",
    noCharset: "Pick at least one character set.",
    badBase64: "Cannot decode: not valid Base64.",
    badUrl: "Cannot decode: malformed %… escape.",
    badJson: "Invalid JSON: ",
    empty: "Nothing yet.",
    strength: ["Very weak", "Weak", "Fair", "Strong", "Very strong"],
  },
};

const UPPER = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER = "abcdefghijklmnopqrstuvwxyz";
const DIGITS = "0123456789";
const SYMBOLS = "!@#$%^&*()-_=+[]{};:,.?/";

// Base64 theo UTF-8: btoa chỉ nhận byte, nên phải mã hoá chuỗi trước.
function b64encode(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(bin);
}

function b64decode(text: string): string {
  const bin = atob(text.replace(/\s+/g, ""));
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  return new TextDecoder("utf-8").decode(bytes);
}

// Số ngẫu nhiên không lệch (loại phần dư cuối dải), tránh sai lệch modulo.
function rand(max: number): number {
  const buf = new Uint32Array(1);
  const limit = Math.floor(4294967296 / max) * max;
  let v = 0;
  do {
    crypto.getRandomValues(buf);
    v = buf[0];
  } while (v >= limit);
  return v % max;
}

function strengthOf(charsetSize: number, length: number): { level: number; bits: number } {
  const bits = charsetSize > 1 ? length * Math.log2(charsetSize) : 0;
  const level = bits >= 100 ? 4 : bits >= 80 ? 3 : bits >= 60 ? 2 : bits >= 40 ? 1 : 0;
  return { level, bits: Math.round(bits) };
}

export default function ToolsPanel({ open, onClose }: { open: boolean; onClose: () => void }) {
  const lang: Lang = getLang() === "en" ? "en" : "vi";
  const T = TEXT[lang];
  const [tool, setTool] = useState<Tool>("base64");
  const [input, setInput] = useState("");
  const [output, setOutput] = useState("");
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  // Tuỳ chọn tạo mật khẩu.
  const [len, setLen] = useState(20);
  const [upper, setUpper] = useState(true);
  const [lower, setLower] = useState(true);
  const [digits, setDigits] = useState(true);
  const [symbols, setSymbols] = useState(true);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => window.removeEventListener("keydown", onKey, { capture: true });
  }, [open, onClose]);

  // Đổi công cụ thì dọn kết quả cũ để không đọc nhầm kết quả của công cụ trước.
  const pick = (next: Tool) => {
    setTool(next);
    setOutput("");
    setError("");
  };

  const charset = () =>
    (upper ? UPPER : "") + (lower ? LOWER : "") + (digits ? DIGITS : "") + (symbols ? SYMBOLS : "");

  const generate = () => {
    const cs = charset();
    if (!cs) {
      setError(T.noCharset);
      setOutput("");
      return;
    }
    let out = "";
    for (let i = 0; i < len; i++) out += cs[rand(cs.length)];
    setError("");
    setOutput(out);
  };

  const run = (dir: "encode" | "decode") => {
    setError("");
    try {
      if (tool === "base64") setOutput(dir === "encode" ? b64encode(input) : b64decode(input));
      else setOutput(dir === "encode" ? encodeURIComponent(input) : decodeURIComponent(input));
    } catch {
      setOutput("");
      setError(tool === "base64" ? T.badBase64 : T.badUrl);
    }
  };

  const formatJson = (pretty: boolean) => {
    setError("");
    try {
      const value = JSON.parse(input) as unknown;
      setOutput(JSON.stringify(value, null, pretty ? 2 : 0));
    } catch (e) {
      setOutput("");
      setError(T.badJson + (e instanceof Error ? e.message : String(e)));
    }
  };

  const hash = async () => {
    if (!input) {
      setOutput("");
      return;
    }
    const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(input));
    setError("");
    setOutput(
      Array.from(new Uint8Array(buf))
        .map((b) => b.toString(16).padStart(2, "0"))
        .join(""),
    );
  };

  const copy = async () => {
    const text = output || error;
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1400);
    } catch {
      setError(lang === "vi" ? "Không chép được vào clipboard." : "Could not copy.");
    }
  };

  if (!open) return null;

  const textTool = tool !== "password";
  const isHash = tool === "hash";
  const csSize = charset().length;
  const strength = strengthOf(csSize, len);

  return (
    <div className="tp-overlay" onMouseDown={onClose}>
      <div
        className="tp-card"
        role="dialog"
        aria-modal="true"
        aria-label={T.title}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <header className="tp-head">
          <h2>{T.title}</h2>
          <button className="tp-close" onClick={onClose} aria-label={T.close}>
            ×
          </button>
        </header>
        <div className="tp-tabs" role="tablist">
          {TOOLS.map((k) => (
            <button
              key={k}
              type="button"
              role="tab"
              aria-selected={tool === k}
              className={`tp-tab${tool === k ? " on" : ""}`}
              onClick={() => pick(k)}
            >
              {T.tools[k]}
            </button>
          ))}
        </div>
        <div className="tp-body">
          <section className="tp-col">
            {textTool && (
              <>
                <label className="tp-label" htmlFor="tp-in">
                  {isHash && lang === "vi" ? "Văn bản cần băm" : isHash ? "Text to hash" : T.source}
                </label>
                <textarea
                  id="tp-in"
                  className="tp-area"
                  value={input}
                  spellCheck={false}
                  placeholder={T.placeholder}
                  onChange={(e) => {
                    setInput(e.target.value);
                    setError("");
                  }}
                />
              </>
            )}
            {tool === "password" && (
              <div className="tp-options">
                <div className="tp-slider">
                  <span>{T.length}</span>
                  <input
                    type="range"
                    min={8}
                    max={64}
                    value={len}
                    onChange={(e) => setLen(Number(e.target.value))}
                  />
                  <b>{len}</b>
                </div>
                <label className="tp-check">
                  <input type="checkbox" checked={upper} onChange={(e) => setUpper(e.target.checked)} />
                  {T.upper}
                </label>
                <label className="tp-check">
                  <input type="checkbox" checked={lower} onChange={(e) => setLower(e.target.checked)} />
                  {T.lower}
                </label>
                <label className="tp-check">
                  <input type="checkbox" checked={digits} onChange={(e) => setDigits(e.target.checked)} />
                  {T.digits}
                </label>
                <label className="tp-check">
                  <input type="checkbox" checked={symbols} onChange={(e) => setSymbols(e.target.checked)} />
                  {T.symbols}
                </label>
                <div className={`tp-strength lv${strength.level}`}>
                  {T.strength[strength.level]} · {strength.bits} bit
                </div>
              </div>
            )}
            <div className="tp-actions">
              {(tool === "base64" || tool === "url") && (
                <>
                  <button type="button" className="tp-btn primary" onClick={() => run("encode")}>
                    {T.encode}
                  </button>
                  <button type="button" className="tp-btn" onClick={() => run("decode")}>
                    {T.decode}
                  </button>
                </>
              )}
              {tool === "json" && (
                <>
                  <button type="button" className="tp-btn primary" onClick={() => formatJson(true)}>
                    {T.beautify}
                  </button>
                  <button type="button" className="tp-btn" onClick={() => formatJson(false)}>
                    {T.minify}
                  </button>
                </>
              )}
              {tool === "password" && (
                <button type="button" className="tp-btn primary" onClick={generate}>
                  {T.generate}
                </button>
              )}
              {isHash && (
                <>
                  <button type="button" className="tp-btn primary" onClick={() => void hash()}>
                    {T.sha}
                  </button>
                  <button
                    type="button"
                    className="tp-btn"
                    onClick={() => {
                      setError("");
                      setOutput(crypto.randomUUID());
                    }}
                  >
                    {T.uuid}
                  </button>
                </>
              )}
            </div>
          </section>
          <section className="tp-col">
            <label className="tp-label" htmlFor="tp-out">
              {T.result}
            </label>
            <textarea
              id="tp-out"
              className="tp-area out"
              readOnly
              spellCheck={false}
              value={error || output}
              placeholder={T.empty}
              data-error={error ? "1" : undefined}
            />
            <div className="tp-actions">
              <button type="button" className="tp-btn" onClick={() => void copy()} disabled={!output && !error}>
                {copied ? T.copied : T.copy}
              </button>
            </div>
          </section>
        </div>
        <footer className="tp-hint">{T.hint}</footer>
      </div>
    </div>
  );
}
