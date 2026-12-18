import { useSyncExternalStore } from "react";

/**
 * Dịch vụ AI người dùng tự chọn bằng khoá API của chính họ (Claude, OpenAI, Gemini).
 *
 * Khoá chỉ giữ trong `sessionStorage` của tab này: đóng tab là mất, không lên máy chủ để lưu. Mỗi
 * lần hỏi, khoá đi kèm yêu cầu tới máy chủ VietNotion; máy chủ che định danh rồi mới gọi dịch vụ
 * bằng khoá đó, và không lưu hay ghi nhật ký khoá.
 */
export type AiVendor = "default" | "anthropic" | "openai" | "gemini";

export interface AiChoice {
  vendor: AiVendor;
  model: string;
  key: string;
}

export const VENDORS: { id: AiVendor; label: string; short: string }[] = [
  { id: "default", label: "VietNotion (mặc định)", short: "VietNotion" },
  { id: "anthropic", label: "Claude (Anthropic)", short: "Claude" },
  { id: "openai", label: "OpenAI", short: "OpenAI" },
  { id: "gemini", label: "Gemini (Google)", short: "Gemini" },
];

/** Mô hình gợi ý theo dịch vụ (mã lấy từ trang tài liệu chính thức, 12/2026); mục đầu là mặc định. */
export const MODELS: Record<Exclude<AiVendor, "default">, string[]> = {
  anthropic: ["claude-sonnet-5-5", "claude-opus-5-5", "claude-haiku-5-5", "claude-fable-5-2"],
  openai: ["gpt-6.2-sol", "gpt-6-luna", "gpt-6.3-astra"],
  gemini: ["gemini-3.8-flash", "gemini-3.5-flash-lite", "gemini-3.1-flash-lite"],
};

const KEY = "vietnotion.ai";
const CHANGE = "vn-ai-choice";
const DEFAULT: AiChoice = { vendor: "default", model: "", key: "" };

function parse(raw: string | null): AiChoice {
  if (!raw) return DEFAULT;
  try {
    const value = JSON.parse(raw) as Partial<AiChoice>;
    if (value.vendor === "anthropic" || value.vendor === "openai" || value.vendor === "gemini") {
      return { vendor: value.vendor, model: String(value.model ?? ""), key: String(value.key ?? "") };
    }
  } catch {
    // Hỏng thì quay về mặc định.
  }
  return DEFAULT;
}

export function storedAiChoice(): AiChoice {
  try {
    return parse(window.sessionStorage.getItem(KEY));
  } catch {
    return DEFAULT;
  }
}

export function saveAiChoice(choice: AiChoice): void {
  try {
    if (choice.vendor === "default") window.sessionStorage.removeItem(KEY);
    else window.sessionStorage.setItem(KEY, JSON.stringify(choice));
  } catch {
    // Không lưu được (chế độ riêng tư): bỏ qua.
  }
  window.dispatchEvent(new Event(CHANGE));
}

/** Đang dùng khoá riêng và đã đủ thông tin để gọi. */
export function ownKeyActive(choice: AiChoice): boolean {
  return choice.vendor !== "default" && choice.key.trim() !== "" && choice.model.trim() !== "";
}

/** Tiêu đề gửi kèm yêu cầu AI khi dùng khoá riêng; mặc định thì không gửi gì. */
export function aiHeaders(choice: AiChoice = storedAiChoice()): Record<string, string> {
  if (!ownKeyActive(choice)) return {};
  return {
    "x-vietnotion-ai-vendor": choice.vendor,
    "x-vietnotion-ai-model": choice.model.trim(),
    "x-vietnotion-ai-key": choice.key.trim(),
  };
}

/** Chỉ hai đường gọi mô hình nhận khoá; các yêu cầu khác không mang khoá theo. */
export function needsAiHeaders(method: string, path: string): boolean {
  return method === "POST" && (path === "/api/ai/chat" || /^\/api\/pages\/\d+\/ai\/suggestions$/.test(path));
}

function subscribe(notify: () => void): () => void {
  window.addEventListener(CHANGE, notify);
  window.addEventListener("storage", notify);
  return () => {
    window.removeEventListener(CHANGE, notify);
    window.removeEventListener("storage", notify);
  };
}

function snapshot(): string {
  try {
    return window.sessionStorage.getItem(KEY) ?? "";
  } catch {
    return "";
  }
}

export function useAiChoice(): AiChoice {
  const raw = useSyncExternalStore(subscribe, snapshot, () => "");
  return parse(raw || null);
}

export function vendorShort(vendor: AiVendor): string {
  return VENDORS.find((item) => item.id === vendor)?.short ?? vendor;
}
