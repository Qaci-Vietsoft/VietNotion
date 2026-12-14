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
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => resolve(null);
  });
}

async function run<T>(mode: IDBTransactionMode, work: (store: IDBObjectStore) => IDBRequest<T>): Promise<T | undefined> {
  const db = await openDb();
  if (!db) return undefined;
  return new Promise((resolve) => {
    const tx = db.transaction(STORE, mode);
    const request = work(tx.objectStore(STORE));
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
