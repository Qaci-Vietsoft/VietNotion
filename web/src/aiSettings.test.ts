import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { aiHeaders, needsAiHeaders, ownKeyActive, saveAiChoice, storedAiChoice } from "./aiSettings";
import { api } from "./api";

/** Khoá AI riêng: chỉ giữ trong phiên của tab, chỉ đi kèm hai đường gọi mô hình. */
describe("dịch vụ AI bằng khoá riêng", () => {
  beforeEach(() => {
    sessionStorage.clear();
    localStorage.clear();
  });
  afterEach(() => vi.restoreAllMocks());

  it("mac_dinh_la_mo_hinh_cua_vietnotion_va_khong_gui_tieu_de_nao", () => {
    expect(storedAiChoice().vendor).toBe("default");
    expect(aiHeaders()).toEqual({});
  });

  it("chon_dich_vu_thi_giu_trong_session_va_gui_du_ba_tieu_de", () => {
    saveAiChoice({ vendor: "anthropic", model: "claude-sonnet-5-5", key: " sk-ant-0123456789 " });
    expect(sessionStorage.getItem("vietnotion.ai")).not.toBeNull();
    expect(localStorage.length).toBe(0);
    expect(aiHeaders()).toEqual({
      "x-vietnotion-ai-vendor": "anthropic",
      "x-vietnotion-ai-model": "claude-sonnet-5-5",
      "x-vietnotion-ai-key": "sk-ant-0123456789",
    });
  });

  it("chon_lai_mac_dinh_thi_xoa_khoa", () => {
    saveAiChoice({ vendor: "openai", model: "gpt-6.2-sol", key: "sk-0123456789" });
    saveAiChoice({ vendor: "default", model: "", key: "" });
    expect(sessionStorage.getItem("vietnotion.ai")).toBeNull();
    expect(aiHeaders()).toEqual({});
  });

  it("thieu_khoa_hay_mo_hinh_thi_chua_dung_khoa_rieng", () => {
    expect(ownKeyActive({ vendor: "gemini", model: "gemini-3.8-flash", key: "" })).toBe(false);
    expect(ownKeyActive({ vendor: "gemini", model: "", key: "AIza0123456789" })).toBe(false);
  });

  it("chi_hai_duong_goi_mo_hinh_nhan_khoa", () => {
    expect(needsAiHeaders("POST", "/api/ai/chat")).toBe(true);
    expect(needsAiHeaders("POST", "/api/pages/12/ai/suggestions")).toBe(true);
    expect(needsAiHeaders("GET", "/api/ai/status")).toBe(false);
    expect(needsAiHeaders("POST", "/api/pages/12/ai/suggestions/3/accept")).toBe(false);
    expect(needsAiHeaders("POST", "/api/pages/12/blocks")).toBe(false);
  });

  it("yeu_cau_hoi_dap_mang_khoa_con_yeu_cau_khac_thi_khong", async () => {
    saveAiChoice({ vendor: "gemini", model: "gemini-3.8-flash", key: "AIza0123456789" });
    const fetchMock = vi.spyOn(globalThis, "fetch").mockImplementation(async () => new Response("{}", { status: 200 }));
    await api.chat({ question: "Nghỉ phép thế nào?", scope: "workspace", workspace: 1 });
    await api.workspaces().catch(() => undefined);
    const headersOf = (call: number) => (fetchMock.mock.calls[call][1]?.headers ?? {}) as Record<string, string>;
    expect(headersOf(0)["x-vietnotion-ai-key"]).toBe("AIza0123456789");
    expect(headersOf(1)["x-vietnotion-ai-key"]).toBeUndefined();
  });
});
