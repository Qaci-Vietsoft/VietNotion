import { beforeEach, describe, expect, it, vi } from "vitest";

/** Ghi ngoại tuyến: bản sửa nằm trên máy, đồng bộ khi có mạng, và không lặng lẽ đè bản của người khác. */

const pending = vi.hoisted(() => new Map<number, Record<string, unknown>>());
vi.mock("./offline", () => ({
  stashEdit: vi.fn(async (e: { page: number }) => void pending.set(e.page, e)),
  pendingEdit: vi.fn(async (p: number) => pending.get(p)),
  pendingEdits: vi.fn(async () => [...pending.values()]),
  dropEdit: vi.fn(async (p: number) => void pending.delete(p)),
}));

const server = vi.hoisted(() => ({ blocks: [] as unknown[] }));
const saved = vi.hoisted(() => ({ calls: [] as unknown[][] }));
vi.mock("./api", () => ({
  api: { blocks: vi.fn(async () => server.blocks) },
  NetworkError: class NetworkError extends Error {},
}));
vi.mock("./pageSync", () => ({
  savePage: vi.fn(async (...args: unknown[]) => {
    saved.calls.push(args);
    return [];
  }),
}));

import { resolveConflict, signature, stash, syncAll, syncPage } from "./offlineSync";
import type { ServerBlock } from "./editor/serialize";

const block = (id: number, content: string): ServerBlock => ({
  id,
  type: "paragraph",
  content,
  props: {},
  parent_block_id: null,
  position: id,
});
const doc = [{ id: "1", type: "paragraph", props: {}, content: [{ type: "text", text: "sửa lúc mất mạng", styles: {} }], children: [] }];

beforeEach(() => {
  pending.clear();
  saved.calls.length = 0;
  server.blocks = [block(1, "gốc")];
});

describe("ghi ngoại tuyến", () => {
  it("máy chủ chưa đổi thì đồng bộ ghi bản trên máy rồi xoá khỏi hàng chờ", async () => {
    await stash(5, doc, [block(1, "gốc")]);
    expect(pending.has(5)).toBe(true);
    expect(await syncPage(5)).toBe("synced");
    expect(saved.calls).toHaveLength(1);
    expect(pending.has(5)).toBe(false);
  });

  it("máy chủ đã bị sửa nơi khác thì KHÔNG ghi đè, giữ bản trên máy và báo xung đột", async () => {
    await stash(5, doc, [block(1, "gốc")]);
    server.blocks = [block(1, "người khác vừa sửa")];
    expect(await syncPage(5)).toBe("conflict");
    expect(saved.calls).toHaveLength(0);
    expect(pending.get(5)?.conflict).toBe(true);
    // Đồng bộ lại lần nữa vẫn không đè.
    expect(await syncAll()).toEqual({ synced: [], conflicts: [5] });
    expect(saved.calls).toHaveLength(0);
  });

  it("sửa nhiều lần ngoại tuyến giữ nguyên mốc gốc của lần đầu", async () => {
    await stash(5, doc, [block(1, "gốc")]);
    await stash(5, doc, [block(1, "đã thay đổi trên máy")]);
    expect(pending.get(5)?.base).toBe(signature([block(1, "gốc")]));
  });

  it("giải quyết xung đột: giữ bản của tôi thì ghi, dùng bản máy chủ thì bỏ bản trên máy", async () => {
    await stash(5, doc, [block(1, "gốc")]);
    server.blocks = [block(1, "khác")];
    await syncPage(5);
    await resolveConflict(5, "server");
    expect(saved.calls).toHaveLength(0);
    expect(pending.has(5)).toBe(false);

    await stash(6, doc, [block(1, "gốc")]);
    await resolveConflict(6, "mine");
    expect(saved.calls).toHaveLength(1);
    expect(pending.has(6)).toBe(false);
  });
});
