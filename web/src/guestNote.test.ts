import { afterEach, describe, expect, it, vi } from "vitest";

import type { PageNode, Workspace } from "./api";
import { clearGuestNote, defaultGuestTitle, hasGuestContent, importGuestNote, loadGuestNote, saveGuestNote } from "./guestNote";

const paragraph = (text: string) => ({ id: text, type: "paragraph", props: {}, content: [{ type: "text", text, styles: {} }], children: [] });
const page = (id: number, title = ""): PageNode => ({ id, parent_id: null, title, depth: 0 }) as PageNode;

function fakeApi(overrides: Partial<Record<string, unknown>> = {}) {
  return {
    createWorkspace: vi.fn(async (name: string): Promise<Workspace> => ({ id: 9, name, role: "owner" })),
    createRootPage: vi.fn(async () => page(77)),
    blocks: vi.fn(async () => []),
    savePage: vi.fn(async () => []),
    ...overrides,
  };
}

afterEach(() => window.sessionStorage.clear());

describe("lưu tạm trong tab", () => {
  it("luu_doc_xoa", () => {
    expect(loadGuestNote()).toBeNull();
    expect(saveGuestNote({ title: "Nháp", doc: [paragraph("xin chào")] as never })).toBe(true);
    expect(loadGuestNote()?.title).toBe("Nháp");
    clearGuestNote();
    expect(loadGuestNote()).toBeNull();
  });

  it("trang_trong_khong_tinh_la_co_noi_dung", () => {
    expect(hasGuestContent({ doc: [paragraph("")] as never })).toBe(false);
    expect(hasGuestContent({ doc: [paragraph("a")] as never })).toBe(true);
    expect(defaultGuestTitle(new Date(2026, 11, 8))).toBe("Ghi chú nháp ngày 08/12");
  });
});

describe("chuyển vào tài khoản sau khi đăng nhập", () => {
  it("tai_khoan_moi_tu_tao_khong_gian_roi_tao_trang_rieng_tu", async () => {
    saveGuestNote({ title: "Ý tưởng", doc: [paragraph("một"), paragraph("hai")] as never });
    const api = fakeApi();
    const result = await importGuestNote(api, []);
    expect(api.createWorkspace).toHaveBeenCalledWith("Không gian của tôi");
    expect(api.createRootPage).toHaveBeenCalledWith(9, "Ý tưởng", true);
    const [pageId, saved, drafts] = api.savePage.mock.calls[0] as unknown as [number, unknown[], Array<{ content: string }>];
    expect(pageId).toBe(77);
    expect(saved).toEqual([]);
    expect(drafts.map((draft) => draft.content)).toEqual(["một", "hai"]);
    expect(result?.createdWorkspace).toBe(true);
    expect(loadGuestNote()).toBeNull();
  });

  it("tai_khoan_cu_dung_khong_gian_dang_chon_bo_qua_noi_chi_la_khach", async () => {
    saveGuestNote({ title: "Nháp", doc: [paragraph("a")] as never });
    const api = fakeApi();
    const spaces: Workspace[] = [
      { id: 1, name: "Được mời", role: "guest" },
      { id: 2, name: "Của tôi", role: "owner" },
      { id: 3, name: "Nhóm", role: "member" },
    ];
    await importGuestNote(api, spaces, 3);
    expect(api.createWorkspace).not.toHaveBeenCalled();
    expect(api.createRootPage).toHaveBeenCalledWith(3, "Nháp", true);
    saveGuestNote({ title: "Nháp 2", doc: [paragraph("b")] as never });
    await importGuestNote(api, spaces, 1);
    expect(api.createRootPage).toHaveBeenLastCalledWith(2, "Nháp 2", true);
  });

  it("loi_thi_giu_ghi_chu_va_thu_lai_ghi_vao_dung_trang_da_tao", async () => {
    saveGuestNote({ title: "Nháp", doc: [paragraph("a")] as never });
    const api = fakeApi({ savePage: vi.fn().mockRejectedValueOnce(new Error("mất mạng")).mockResolvedValue([]) });
    await expect(importGuestNote(api, [{ id: 2, name: "x", role: "owner" }])).rejects.toThrow("mất mạng");
    expect(loadGuestNote()?.title).toBe("Nháp");
    await importGuestNote(api, [{ id: 2, name: "x", role: "owner" }]);
    expect(api.createRootPage).toHaveBeenCalledTimes(1);
    expect(api.blocks).toHaveBeenCalledWith(77);
    expect(loadGuestNote()).toBeNull();
  });

  it("ghi_chu_trong_thi_khong_tao_gi", async () => {
    saveGuestNote({ title: "Nháp", doc: [paragraph("")] as never });
    const api = fakeApi();
    expect(await importGuestNote(api, [])).toBeNull();
    expect(api.createRootPage).not.toHaveBeenCalled();
    expect(loadGuestNote()).toBeNull();
  });
});
