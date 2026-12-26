import { useEffect, useRef, useState } from "react";

import { ACCENTS, setAccent, setTheme, THEME_LABEL, useTheme, type ThemeChoice } from "../theme";
import { Check, Icon, MonitorSmartphone, Moon, Sun } from "./icons";

const MODES: { id: ThemeChoice; glyph: typeof Sun }[] = [
  { id: "light", glyph: Sun },
  { id: "dark", glyph: Moon },
  { id: "system", glyph: MonitorSmartphone },
];

/**
 * Nút Giao diện: mở bảng chọn Sáng / Tối / Theo máy và màu nhấn. Dùng ở chân thanh bên (bảng mở
 * lên trên) và thanh trên của màn viết thử (mở xuống dưới).
 */
export function ThemeButton({ placement = "up" }: { placement?: "up" | "down" }) {
  const { choice, accent } = useTheme();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const glyph = MODES.find((mode) => mode.id === choice)?.glyph ?? MonitorSmartphone;

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", escape);
    };
  }, [open]);

  const accentLabel = ACCENTS.find((item) => item.id === accent)?.label ?? "Tím";

  return (
    <div className="vn-theme" ref={root}>
      <button
        type="button"
        className="vn-icon-button vn-theme-button"
        aria-label={`Giao diện: ${THEME_LABEL[choice]}, màu ${accentLabel}`}
        aria-haspopup="dialog"
        aria-expanded={open}
        title="Giao diện và màu"
        onClick={() => setOpen((value) => !value)}
      >
        <Icon as={glyph} />
      </button>
      {open ? (
        <div className={`vn-theme-menu is-${placement}`} role="dialog" aria-label="Giao diện và màu">
          <p className="vn-theme-heading" id="vn-theme-mode">
            Giao diện
          </p>
          <div className="vn-theme-modes" role="radiogroup" aria-labelledby="vn-theme-mode">
            {MODES.map((mode) => (
              <button
                key={mode.id}
                type="button"
                role="radio"
                aria-checked={choice === mode.id}
                className="vn-theme-mode"
                onClick={() => setTheme(mode.id)}
              >
                <Icon as={mode.glyph} size={14} />
                {THEME_LABEL[mode.id]}
              </button>
            ))}
          </div>
          <p className="vn-theme-heading" id="vn-theme-accent">
            Màu nhấn
          </p>
          <div className="vn-theme-accents" role="radiogroup" aria-labelledby="vn-theme-accent">
            {ACCENTS.map((item) => (
              <button
                key={item.id}
                type="button"
                role="radio"
                aria-checked={accent === item.id}
                aria-label={item.label}
                title={item.label}
                className="vn-theme-swatch"
                style={{ background: item.swatch }}
                onClick={() => setAccent(item.id)}
              >
                {accent === item.id ? <Icon as={Check} size={14} /> : null}
              </button>
            ))}
          </div>
        </div>
      ) : null}
    </div>
  );
}

/**
 * Ba nút liền nhau Sáng / Tối / Theo máy, bấm là đổi ngay. Dùng ở thanh trên trang giới thiệu, nơi
 * chưa cần bảng màu nhấn.
 */
export function ThemeSwitch() {
  const { choice } = useTheme();
  return (
    <div className="vn-theme-switch" role="radiogroup" aria-label="Giao diện">
      {MODES.map((mode) => (
        <button
          key={mode.id}
          type="button"
          role="radio"
          aria-checked={choice === mode.id}
          aria-label={THEME_LABEL[mode.id]}
          title={THEME_LABEL[mode.id]}
          onClick={() => setTheme(mode.id)}
        >
          <Icon as={mode.glyph} size={16} />
        </button>
      ))}
    </div>
  );
}
