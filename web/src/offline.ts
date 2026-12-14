/**
 * Đọc ngoại tuyến (NOT-15.1, WBS O-1): bản sao trên máy của những gì đã đọc từ máy chủ.
 *
 * Mỗi lần đọc thành công một đường trong [`CACHEABLE`] thì kết quả được ghi vào IndexedDB.
 * Khi không gọi được máy chủ, `request()` trả bản đã lưu thay vì báo lỗi, và phát sự kiện
 * `vn-offline` để giao diện hiện "Đang ngoại tuyến" và **tắt sửa** — sửa lúc mất mạng thì không
 * có chỗ nào nhận, nên thà không cho gõ còn hơn để người dùng tưởng đã lưu.
 *
 * Chỉ lưu đường đọc nội dung (cây trang, trang, khối, nhận xét), không lưu đường xác thực hay
 * tìm kiếm. Thoát thì xoá sạch, để người dùng sau trên cùng máy không đọc được gì.
 */

const DB_NAME = "vietnotion-offline";
const STORE = "responses";
const PENDING = "pending";

const CACHEABLE = [
  /^\/api\/workspaces$/,
  /^\/api\/workspaces\/\d+\/(pages|shared|trash|members|templates|diagram-settings)$/,
  /^\/api\/pages\/\d+$/,
  /^\/api\/pages\/\d+\/(content|tree|links|backlinks|database)$/,
  /^\/api\/pages\/\d+\/collab\/comments(\?include_resolved=true)?$/,
  /^\/api\/databases\/\d+$/,
  /^\/api\/databases\/\d+\/views\/\d+\/rows\?limit=\d+$/,
  /^\/api\/notifications$/,
  /^\/api\/auth\/me$/,
];

export function cacheable(path: string): boolean {
  return CACHEABLE.some((pattern) => pattern.test(path));
}

function openDb(): Promise<IDBDatabase | null> {
  if (typeof indexedDB === "undefined") return Promise.resolve(null);
  return new Promise((resolve) => {
    const request = indexedDB.open(DB_NAME, 2);
    request.onupgradeneeded = () => {
      const names = request.result.objectStoreNames;
      if (!names.contains(STORE)) request.result.createObjectStore(STORE);
      if (!names.contains(PENDING)) request.result.createObjectStore(PENDING);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => resolve(null);
  });
}

async function run<T>(
  mode: IDBTransactionMode,
  work: (store: IDBObjectStore) => IDBRequest<T>,
  storeName: string = STORE,
): Promise<T | undefined> {
  const db = await openDb();
  if (!db) return undefined;
  return new Promise((resolve) => {
    const tx = db.transaction(storeName, mode);
    const request = work(tx.objectStore(storeName));
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => resolve(undefined);
    tx.oncomplete = () => db.close();
  });
}

export interface Cached {
  at: number;
  value: unknown;
}

export async function remember(path: string, value: unknown): Promise<void> {
  if (!cacheable(path)) return;
  await run("readwrite", (store) => store.put({ at: Date.now(), value } satisfies Cached, path));
}

export async function recall(path: string): Promise<Cached | undefined> {
  if (!cacheable(path)) return undefined;
  return (await run<Cached>("readonly", (store) => store.get(path))) ?? undefined;
}

export async function forgetAll(): Promise<void> {
  await run("readwrite", (store) => store.clear());
  await run("readwrite", (store) => store.clear(), PENDING);
}

/**
 * Bản sửa trang gõ lúc mất mạng, chờ đồng bộ khi có mạng lại.
 *
 * `doc` là tài liệu của trình soạn thảo (mở lại trang ngoại tuyến thì hiện đúng bản này).
 * `base` là chữ ký của các khối máy chủ **tại lúc bắt đầu sửa ngoại tuyến**: lúc đồng bộ, nếu
 * máy chủ đã khác `base` thì có người khác sửa trang trong lúc này, và bản trên máy không được
 * lặng lẽ đè lên (`conflict`).
 */
export interface PendingEdit {
  page: number;
  doc: unknown;
  base: string;
  at: number;
  conflict?: boolean;
}

export async function stashEdit(edit: PendingEdit): Promise<void> {
  await run("readwrite", (store) => store.put(edit, edit.page), PENDING);
}

export async function pendingEdit(page: number): Promise<PendingEdit | undefined> {
  return (await run<PendingEdit>("readonly", (store) => store.get(page), PENDING)) ?? undefined;
}

export async function pendingEdits(): Promise<PendingEdit[]> {
  return (await run<PendingEdit[]>("readonly", (store) => store.getAll(), PENDING)) ?? [];
}

export async function dropEdit(page: number): Promise<void> {
  await run("readwrite", (store) => store.delete(page), PENDING);
}

/** Trạng thái mạng như ứng dụng thấy: đổi khi một lần gọi máy chủ hỏng hoặc thành công lại. */
let offline = false;

export function isOffline(): boolean {
  return offline;
}

export function setOffline(value: boolean, since?: number): void {
  if (offline === value) return;
  offline = value;
  window.dispatchEvent(new CustomEvent(value ? "vn-offline" : "vn-online", { detail: { since } }));
}
