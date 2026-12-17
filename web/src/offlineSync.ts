import { api, NetworkError } from "./api";
import { docToBlocks, type EditorBlock, type ServerBlock } from "./editor/serialize";
import { dropEdit, pendingEdit, pendingEdits, stashEdit, type PendingEdit } from "./offline";
import { isHeld } from "./collab/hold";
import { savePage } from "./pageSync";

/**
 * Ghi khi ngoại tuyến (NOT-15.1): gõ lúc mất mạng thì bản sửa nằm trên máy, có mạng lại thì tự đồng bộ.
 *
 * Quy tắc an toàn duy nhất: **không lặng lẽ đè** bản của người khác. Lúc bắt đầu sửa ngoại tuyến ta
 * nhớ chữ ký các khối máy chủ (`base`); lúc đồng bộ, nếu máy chủ đã khác `base` thì trang bị sửa ở
 * nơi khác trong lúc này. Khi đó bản trên máy được giữ nguyên, đánh dấu `conflict`, và người dùng
 * chọn giữ bản nào — không bản nào bị mất.
 */

/** Chữ ký nội dung của chuỗi khối: đổi khi nội dung, kiểu, thuộc tính hoặc chỗ đứng đổi. */
export function signature(blocks: ServerBlock[]): string {
  return JSON.stringify(
    [...blocks]
      .sort((a, b) => a.id - b.id)
      .map((b) => [b.id, b.type, b.content, b.props ?? {}, b.parent_block_id, b.position]),
  );
}

/** Giữ bản sửa của trang trên máy. `base` chỉ đặt một lần, ở lần sửa ngoại tuyến đầu tiên. */
export async function stash(page: number, doc: unknown, serverBlocks: ServerBlock[]): Promise<void> {
  const existing = await pendingEdit(page);
  await stashEdit({
    page,
    doc,
    base: existing?.base ?? signature(serverBlocks),
    at: Date.now(),
    conflict: existing?.conflict,
  });
}

export type SyncOutcome = "none" | "synced" | "conflict" | "offline";

/** Đồng bộ bản sửa chờ của một trang. */
export async function syncPage(page: number): Promise<SyncOutcome> {
  const edit = await pendingEdit(page);
  if (!edit) return "none";
  if (edit.conflict) return "conflict";
  // Chữ đang chờ CRDT gộp lúc nối lại: ghi thêm bằng REST sẽ nhân đôi chữ.
  if (isHeld(page)) return "none";
  try {
    const server = await api.blocks(page);
    if (signature(server) !== edit.base) {
      await stashEdit({ ...edit, conflict: true });
      return "conflict";
    }
    await savePage(page, server, docToBlocks(edit.doc as EditorBlock[]), new Map());
    await dropEdit(page);
    return "synced";
  } catch (reason) {
    if (reason instanceof NetworkError) return "offline";
    throw reason;
  }
}

/** Giải quyết xung đột: giữ bản trên máy (ghi đè máy chủ) hoặc bỏ nó. */
export async function resolveConflict(page: number, keep: "mine" | "server"): Promise<void> {
  const edit = await pendingEdit(page);
  if (!edit) return;
  if (keep === "mine") {
    const server = await api.blocks(page);
    await savePage(page, server, docToBlocks(edit.doc as EditorBlock[]), new Map());
  }
  await dropEdit(page);
}

export async function syncAll(): Promise<{ synced: number[]; conflicts: number[] }> {
  const result = { synced: [] as number[], conflicts: [] as number[] };
  for (const edit of await pendingEdits()) {
    const outcome = await syncPage(edit.page).catch(() => "offline" as const);
    if (outcome === "synced") result.synced.push(edit.page);
    if (outcome === "conflict") result.conflicts.push(edit.page);
    if (outcome === "offline") break;
  }
  if (result.synced.length || result.conflicts.length) {
    window.dispatchEvent(new CustomEvent("vn-synced", { detail: result }));
  }
  return result;
}

/**
 * Có bản sửa chờ thì hỏi máy chủ định kỳ: lúc ngoại tuyến không có yêu cầu nào khác chạy nên
 * không ai biết mạng đã về. `vn-online` và sự kiện `online` của trình duyệt cũng kích hoạt ngay.
 */
export function startBackgroundSync(everyMs = 10_000): () => void {
  let busy = false;
  const tick = async () => {
    if (busy) return;
    busy = true;
    try {
      if ((await pendingEdits()).length) {
        const alive = await fetch("/api/health").then((r) => r.ok, () => false);
        if (alive) await syncAll();
      }
    } finally {
      busy = false;
    }
  };
  const timer = window.setInterval(() => void tick(), everyMs);
  window.addEventListener("online", tick);
  window.addEventListener("vn-online", tick);
  void tick();
  return () => {
    window.clearInterval(timer);
    window.removeEventListener("online", tick);
    window.removeEventListener("vn-online", tick);
  };
}

export type { PendingEdit };
