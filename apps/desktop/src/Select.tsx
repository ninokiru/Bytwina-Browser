// Hộp chọn tự dựng thay cho <select> gốc của Windows.
//
// <select> để hệ điều hành vẽ danh sách, nên không thể đổi bo góc, màu nền,
// khoảng cách hay hiệu ứng như phần còn lại của giao diện. Component này giữ
// đúng hành vi bàn phím của một listbox (Enter/Space mở, mũi tên di chuyển,
// Esc đóng) và dùng chung biến màu của ứng dụng.
import { useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import { CheckIcon, ChevronDownIcon } from "./Icons";

export interface SelectOption {
  value: string;
  label: string;
}

interface Props {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  ariaLabel?: string;
  disabled?: boolean;
  /** Canh danh sách về bên phải khi hộp chọn nằm sát mép. */
  align?: "start" | "end";
}

export default function Select({
  value,
  options,
  onChange,
  ariaLabel,
  disabled = false,
  align = "start",
}: Props) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const rootRef = useRef<HTMLDivElement>(null);
  const listId = useId();
  const current = options.find((o) => o.value === value) ?? options[0];

  // Mở danh sách thì đặt con trỏ lên mục đang chọn.
  useEffect(() => {
    if (!open) return;
    const idx = options.findIndex((o) => o.value === value);
    setActive(idx >= 0 ? idx : 0);
  }, [open, options, value]);

  // Bấm ra ngoài hoặc cuộn trang thì đóng, giống popup của trình duyệt.
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("pointerdown", onDown, true);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", onDown, true);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  const pick = (next: string) => {
    setOpen(false);
    if (next !== value) onChange(next);
  };

  const onButtonKey = (e: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (!open && (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      setOpen(true);
      return;
    }
    if (!open) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const dir = e.key === "ArrowDown" ? 1 : -1;
      setActive((i) => (i + dir + options.length) % options.length);
    } else if (e.key === "Home") {
      e.preventDefault();
      setActive(0);
    } else if (e.key === "End") {
      e.preventDefault();
      setActive(options.length - 1);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      const opt = options[active];
      if (opt) pick(opt.value);
    } else if (e.key === "Tab") {
      setOpen(false);
    }
  };

  return (
    <div className="sel" ref={rootRef}>
      <button
        type="button"
        className={`sel-btn${open ? " open" : ""}`}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-label={ariaLabel}
        disabled={disabled}
        onClick={() => setOpen((v) => !v)}
        onKeyDown={onButtonKey}
      >
        <span className="sel-value">{current?.label ?? value}</span>
        <ChevronDownIcon className="sel-chevron" />
      </button>
      {open && (
        <ul
          id={listId}
          className={`sel-menu${align === "end" ? " align-end" : ""}`}
          role="listbox"
          aria-label={ariaLabel}
          tabIndex={-1}
        >
          {options.map((o, i) => (
            <li
              key={o.value}
              role="option"
              aria-selected={o.value === value}
              className={`sel-option${i === active ? " active" : ""}`}
              onPointerEnter={() => setActive(i)}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => pick(o.value)}
            >
              <span>{o.label}</span>
              {o.value === value && <CheckIcon className="sel-check" />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
