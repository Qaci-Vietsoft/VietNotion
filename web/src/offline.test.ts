import { afterEach, beforeEach, expect, it, vi } from "vitest";

/** Đọc ngoại tuyến: mất mạng thì đọc bản đã lưu và báo ngoại tuyến; ghi thì vẫn báo lỗi. */

const store = vi.hoisted(() => new Map<string, { at: number; value: unknown }>());
vi.mock("./offline", async () => {
  const real = await vi.importActual<typeof import("./offline")>("./offline");
  return {
    ...real,
    remember: vi.fn(async (path: string, value: unknown) => {
      if (real.cacheable(path)) store.set(path, { at: 1000, value });
    }),
    recall: vi.fn(async (path: string) => store.get(path)),
  };
});

import { api, NetworkError } from "./api";
import { cacheable } from "./offline";

const events: string[] = [];
const listen = (event: Event) => events.push(event.type);

beforeEach(() => {
  store.clear();
  events.length = 0;
  window.addEventListener("vn-offline", listen);
  window.addEventListener("vn-online", listen);
});
afterEach(() => {
  window.removeEventListener("vn-offline", listen);
  window.removeEventListener("vn-online", listen);
  vi.unstubAllGlobals();
});

it("chi_luu_duong_doc_noi_dung_khong_luu_xac_thuc_hay_tim_kiem", () => {
  expect(cacheable("/api/pages/3/content")).toBe(true);
  expect(cacheable("/api/databases/4/views/2/rows?limit=200")).toBe(true);
  expect(cacheable("/api/workspaces/1/pages")).toBe(true);
  expect(cacheable("/api/auth/login")).toBe(false);
  expect(cacheable("/api/search?q=abc")).toBe(false);
});

it("mat_mang_thi_doc_ban_da_luu_ghi_thi_bao_loi_co_mang_lai_thi_tat_bao", async () => {
  const blocks = [{ id: 1, type: "paragraph", content: "Xin chào", props: {}, parent_block_id: null, position: 1 }];
  vi.stubGlobal("fetch", vi.fn(async () => new Response(JSON.stringify({ blocks }), { status: 200 })));
  expect(await api.blocks(3)).toEqual(blocks);
  await vi.waitFor(() => expect(store.has("/api/pages/3/content")).toBe(true));

  vi.stubGlobal("fetch", vi.fn(async () => Promise.reject(new TypeError("Failed to fetch"))));
  expect(await api.blocks(3)).toEqual(blocks);
  expect(events).toEqual(["vn-offline"]);
  await expect(api.createBlock(3, { type: "paragraph", content: "x", props: {} } as never)).rejects.toBeInstanceOf(NetworkError);
  // Trang chưa từng mở thì không có bản lưu: báo lỗi mạng như cũ.
  await expect(api.blocks(99)).rejects.toBeInstanceOf(NetworkError);

  vi.stubGlobal("fetch", vi.fn(async () => new Response(JSON.stringify({ blocks }), { status: 200 })));
  await api.blocks(3);
  expect(events).toEqual(["vn-offline", "vn-online"]);
});
