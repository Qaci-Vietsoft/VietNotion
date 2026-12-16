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
  return `${choice}:${effective}`;
}

/** Lựa chọn hiện tại và giao diện thực đang hiện (đã quy "theo máy" về sáng hoặc tối). */
export function useTheme(): { choice: ThemeChoice; effective: "light" | "dark" } {
  const value = useSyncExternalStore(subscribe, snapshot, () => "system:light");
  const [choice, effective] = value.split(":") as [ThemeChoice, "light" | "dark"];
  return { choice, effective };
}
