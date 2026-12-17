/**
 * Trang đang giữ bản sửa trên máy để chờ CRDT gộp (mất kết nối sửa chung nhưng chưa mất mạng).
 *
 * Bản sửa chờ trong IndexedDB sẽ bị đường đồng bộ nền (`offlineSync.syncPage`) ghi bằng REST. Với
 * chữ đang nằm trong tài liệu CRDT, ghi thêm bằng REST sẽ nhân đôi chữ khi nối lại, nên trong lúc
 * giữ thì đường nền bỏ qua trang đó. Chỉ nhớ trong bộ nhớ: tải lại trang là về đường cũ (kiểm
 * xung đột rồi ghi), bản sửa không mất.
 */
const held = new Set<number>();

export const holdPage = (page: number) => void held.add(page);
export const releasePage = (page: number) => void held.delete(page);
export const isHeld = (page: number) => held.has(page);
