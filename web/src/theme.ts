import { useSyncExternalStore } from "react";

/**
 * Giao diện sáng / tối, như design system VietSoft: `data-theme` trên <html> là `light` hoặc
 * `dark`; không có thuộc tính thì theo máy. Lựa chọn lưu trong trình duyệt (chỉ là tiện ích
 * của từng máy, mất thì quay về theo máy).
 */
export type ThemeChoice = "light" | "dark" | "system";

const KEY = "vietnotion.theme";
const CHANGE = "vn-theme";

export function storedTheme(): ThemeChoice {
  try {
    const value = window.localStorage.getItem(KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch {
    return "system";
  }
}

export function applyTheme(choice: ThemeChoice): void {
  const root = document.documentElement;
  if (choice === "system") root.removeAttribute("data-theme");
  else root.setAttribute("data-theme", choice);
}

export function setTheme(choice: ThemeChoice): void {
  try {
    if (choice === "system") window.localStorage.removeItem(KEY);
    else window.localStorage.setItem(KEY, choice);
  } catch {
    // Không lưu được (chế độ riêng tư): vẫn đổi cho phiên này.
  }
  applyTheme(choice);
  window.dispatchEvent(new Event(CHANGE));
}

/** Thứ tự khi bấm nút: Sáng → Tối → Theo máy → Sáng. */
export function nextTheme(choice: ThemeChoice): ThemeChoice {
  return choice === "light" ? "dark" : choice === "dark" ? "system" : "light";
}

export const THEME_LABEL: Record<ThemeChoice, string> = {
  light: "Sáng",
  dark: "Tối",
  system: "Theo máy",
};

/** Màu nhấn: logo, nút chính, link, mục đang chọn, vòng focus. Lưu riêng từng máy như sáng/tối. */
export type AccentChoice = "indigo" | "blue" | "teal" | "green" | "orange" | "rose";

const ACCENT_KEY = "vietnotion.accent";

/** Thứ tự hiện trong bảng chọn; `swatch` là màu nút chính ở giao diện sáng. */
export const ACCENTS: { id: AccentChoice; label: string; swatch: string }[] = [
  { id: "indigo", label: "Tím", swatch: "#4338ca" },
  { id: "blue", label: "Xanh dương", swatch: "#1d4ed8" },
  { id: "teal", label: "Xanh ngọc", swatch: "#0f766e" },
  { id: "green", label: "Xanh lá", swatch: "#15803d" },
  { id: "orange", label: "Cam", swatch: "#c2410c" },
  { id: "rose", label: "Hồng", swatch: "#be123c" },
];

function isAccent(value: unknown): value is AccentChoice {
  return ACCENTS.some((accent) => accent.id === value);
}

export function storedAccent(): AccentChoice {
  try {
    const value = window.localStorage.getItem(ACCENT_KEY);
    return isAccent(value) ? value : "indigo";
  } catch {
    return "indigo";
  }
}

/** Tím là mặc định nên không đặt thuộc tính; màu khác đặt `data-accent` trên <html>. */
export function applyAccent(choice: AccentChoice): void {
  const root = document.documentElement;
  if (choice === "indigo") root.removeAttribute("data-accent");
  else root.setAttribute("data-accent", choice);
  // Thanh trạng thái của trình duyệt và app đã cài cũng đổi theo.
  const meta = document.querySelector('meta[name="theme-color"]');
  const swatch = ACCENTS.find((accent) => accent.id === choice)?.swatch;
  if (meta && swatch) meta.setAttribute("content", swatch);
}

export function setAccent(choice: AccentChoice): void {
  try {
    if (choice === "indigo") window.localStorage.removeItem(ACCENT_KEY);
    else window.localStorage.setItem(ACCENT_KEY, choice);
  } catch {
    // Không lưu được (chế độ riêng tư): vẫn đổi cho phiên này.
  }
  applyAccent(choice);
  window.dispatchEvent(new Event(CHANGE));
}

function systemDark(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia("(prefers-color-scheme: dark)").matches;
}

function subscribe(notify: () => void): () => void {
  window.addEventListener(CHANGE, notify);
  const media = typeof window.matchMedia === "function" ? window.matchMedia("(prefers-color-scheme: dark)") : null;
  media?.addEventListener?.("change", notify);
  return () => {
    window.removeEventListener(CHANGE, notify);
    media?.removeEventListener?.("change", notify);
  };
}

function snapshot(): string {
  const choice = storedTheme();
  const effective = choice === "system" ? (systemDark() ? "dark" : "light") : choice;
  return `${choice}:${effective}:${storedAccent()}`;
}

/** Lựa chọn hiện tại, giao diện thực đang hiện (đã quy "theo máy" về sáng hoặc tối) và màu nhấn. */
export function useTheme(): { choice: ThemeChoice; effective: "light" | "dark"; accent: AccentChoice } {
  const value = useSyncExternalStore(subscribe, snapshot, () => "system:light:indigo");
  const [choice, effective, accent] = value.split(":") as [ThemeChoice, "light" | "dark", AccentChoice];
  return { choice, effective, accent };
}
