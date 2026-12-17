import type { PageNode, Workspace } from "./api";
import { docToBlocks, type EditorBlock, type ServerBlock } from "./editor/serialize";
import { savePage } from "./pageSync";

/**
 * Ghi chú viết thử khi chưa đăng nhập ("Viết thử ngay" ở trang giới thiệu).
 *
 * Chỉ nằm trong `sessionStorage` của tab: còn nguyên khi tải lại trang hay khi đăng nhập Google kiểu
 * chuyển trang, tự mất khi đóng tab (đúng ý "thoát là xoá"). Không gửi gì lên máy chủ cho tới khi người
 * dùng đăng nhập; lúc đó {@link importGuestNote} chuyển nó thành một trang riêng tư trong tài khoản.
 */
export interface GuestNote {
  title: string;
  /** `editor.document` của BlockNote. */
  doc: EditorBlock[];
  updatedAt: number;
}

const KEY = "vietnotion.guestNote";
/** Đang chuyển vào tài khoản: chặn chạy hai lần (StrictMode, tải lại giữa chừng). */
const MOVING_KEY = "vietnotion.guestNote.moving";
const MOVING_STALE_MS = 60_000;
/** Trang đã tạo trong lần chuyển trước bị lỗi giữa chừng: thử lại thì ghi tiếp vào đó, không tạo trùng. */
const PAGE_KEY = "vietnotion.guestNote.page";

/** Tên mặc định: "Ghi chú nháp ngày 18/12". */
export function defaultGuestTitle(now = new Date()): string {
  const day = String(now.getDate()).padStart(2, "0");
  const month = String(now.getMonth() + 1).padStart(2, "0");
  return `Ghi chú nháp ngày ${day}/${month}`;
}

function storage(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

export function loadGuestNote(): GuestNote | null {
  try {
    const raw = storage()?.getItem(KEY);
    if (!raw) return null;
    const note = JSON.parse(raw) as GuestNote;
    if (!note || typeof note.title !== "string" || !Array.isArray(note.doc)) return null;
    return note;
  } catch {
    return null;
  }
}

/** Trả `false` khi không lưu được (vượt hạn mức, trình duyệt chặn). */
export function saveGuestNote(note: Omit<GuestNote, "updatedAt">): boolean {
  try {
    storage()?.setItem(KEY, JSON.stringify({ ...note, updatedAt: Date.now() }));
    return true;
  } catch {
    return false;
  }
}

export function clearGuestNote(): void {
  try {
    storage()?.removeItem(KEY);
    storage()?.removeItem(MOVING_KEY);
    storage()?.removeItem(PAGE_KEY);
  } catch {
    /* không có sessionStorage: không có gì để xoá */
  }
}

/** Ghi chú có chữ hay khối nào chưa (trang trống thì không cần giữ, không cần cảnh báo). */
export function hasGuestContent(note: Pick<GuestNote, "doc"> | null): boolean {
  if (!note) return false;
  return docToBlocks(note.doc).some((block) => block.content.trim() !== "" || block.type !== "paragraph");
}

/** Các lời gọi máy chủ cần để chuyển ghi chú, tách ra để kiểm được. */
export interface GuestImportApi {
  createWorkspace: (name: string) => Promise<Workspace>;
  createRootPage: (workspace: number, title: string, isPrivate?: boolean) => Promise<PageNode>;
  /** Khối hiện có của trang (khi ghi tiếp vào trang tạo từ lần lỗi trước). */
  blocks: (page: number) => Promise<ServerBlock[]>;
  savePage?: typeof savePage;
}

export interface ImportedGuestNote {
  workspace: Workspace;
  page: PageNode;
  createdWorkspace: boolean;
}

/**
 * Chuyển ghi chú nháp vào tài khoản vừa đăng nhập: chọn không gian đang dùng (hoặc không gian đầu tiên
 * người dùng được tạo trang), chưa có thì tạo "Không gian của tôi"; tạo trang riêng tư rồi ghi nội dung.
 * Thành công mới xoá ghi chú nháp; lỗi thì ném ra và ghi chú vẫn còn để thử lại.
 */
export async function importGuestNote(
  api: GuestImportApi,
  workspaces: Workspace[],
  preferred: number | null = null,
): Promise<ImportedGuestNote | null> {
  const note = loadGuestNote();
  if (!note || !hasGuestContent(note)) {
    clearGuestNote();
    return null;
  }
  const store = storage();
  const moving = Number(store?.getItem(MOVING_KEY) ?? 0);
  if (moving && Date.now() - moving < MOVING_STALE_MS) return null;
  store?.setItem(MOVING_KEY, String(Date.now()));
  try {
    const writable = workspaces.filter((workspace) => workspace.role !== "guest");
    let workspace = writable.find((candidate) => candidate.id === preferred) ?? writable[0];
    let createdWorkspace = false;
    if (!workspace) {
      workspace = await api.createWorkspace("Không gian của tôi");
      createdWorkspace = true;
    }
    const title = note.title.trim() || defaultGuestTitle();
    const earlier = JSON.parse(store?.getItem(PAGE_KEY) ?? "null") as { page: PageNode; workspace: Workspace } | null;
    let page: PageNode;
    let existing: ServerBlock[] = [];
    if (earlier) {
      ({ page, workspace } = earlier);
      existing = await api.blocks(page.id);
    } else {
      page = await api.createRootPage(workspace.id, title, true);
      store?.setItem(PAGE_KEY, JSON.stringify({ page, workspace }));
    }
    await (api.savePage ?? savePage)(page.id, existing, docToBlocks(note.doc), new Map());
    clearGuestNote();
    return { workspace, page: { ...page, title }, createdWorkspace };
  } catch (error) {
    store?.removeItem(MOVING_KEY);
    throw error;
  }
}
