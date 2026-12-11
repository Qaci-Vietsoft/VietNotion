import type { DraftBlock, ServerBlock } from "./editor/serialize";

/**
 * Lớp gọi API duy nhất của giao diện web.
 *
 * Xác thực là `Authorization: Bearer <token>` (không phải cookie); phiên lấy từ
 * `POST /api/auth/login` với thân `{"subject": "..."}` và chỉ bật khi máy chủ chạy với
 * `VIETNOTION_DEV_AUTH=true`.
 */

const TOKEN_KEY = "vietnotion.token";

export function storedToken(): string | null {
  try {
    return window.localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

export function storeToken(token: string | null): void {
  try {
    if (token) window.localStorage.setItem(TOKEN_KEY, token);
    else window.localStorage.removeItem(TOKEN_KEY);
  } catch {
    /* chế độ riêng tư: phiên chỉ sống trong tab này */
  }
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

/**
 * Không gọi tới được máy chủ. `fetch` ném ra thông báo riêng của từng trình duyệt
 * ("Load failed" ở Safari, "Failed to fetch" ở Chrome) nên phải thay bằng câu tiếng Việt.
 */
export class NetworkError extends Error {
  constructor() {
    super("Không kết nối được máy chủ. Kiểm tra máy chủ còn chạy rồi thử lại.");
  }
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
  token = storedToken(),
): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, {
      method,
      headers: {
        ...(body === undefined ? {} : { "content-type": "application/json" }),
        ...(token ? { authorization: `Bearer ${token}` } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new NetworkError();
  }
  return read<T>(response);
}

/**
 * Đọc thân phản hồi.
 *
 * Máy chủ trả lý do từ chối dưới dạng **chữ thuần** (`ApiError::Rejected`), không phải JSON.
 * Cứ `JSON.parse` thì câu tiếng Việt giải thích lý do biến thành một lỗi cú pháp của trình
 * duyệt, và người dùng thấy "Unexpected token" thay vì "Kiểu khối không được hỗ trợ".
 */
async function read<T>(response: Response): Promise<T> {
  if (response.status === 204) return undefined as T;
  const text = await response.text();
  let payload: unknown = null;
  if (text) {
    try {
      payload = JSON.parse(text) as unknown;
    } catch {
      payload = text;
    }
  }
  if (!response.ok) {
    const detail =
      typeof payload === "string" && payload.trim() !== ""
        ? payload
        : payload && typeof payload === "object" && "error" in payload
          ? String((payload as { error: unknown }).error)
          : response.statusText;
    throw new ApiError(response.status, detail);
  }
  return payload as T;
}

/** Gửi nguyên byte của một tệp; dùng cho nhập tệp và tải ảnh lên. */
async function sendBytes<T>(
  path: string,
  bytes: ArrayBuffer | Uint8Array,
  token = storedToken(),
): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, {
      method: "POST",
      headers: {
        "content-type": "application/octet-stream",
        ...(token ? { authorization: `Bearer ${token}` } : {}),
      },
      body: bytes as BodyInit,
    });
  } catch {
    throw new NetworkError();
  }
  return read<T>(response);
}

export interface Workspace {
  id: number;
  name: string;
  role: string;
}

export interface PageNode {
  id: number;
  parent_id: number | null;
  title: string;
  depth: number;
}

export interface SearchHit {
  page_id: number;
  title: string;
  excerpt: string | null;
  score: number;
}

/** Một trang được nhắc tới ở chỗ khác: chỉ cần định danh và tiêu đề hiện hành. */
export interface PageRef {
  id: number;
  title: string;
}

export interface LinkTarget {
  target_id: number;
  title: string;
  deleted: boolean;
  openable: boolean;
}

export type AiOperation = "write" | "summarize" | "translate";

export interface AiSuggestion {
  id: number;
  operation: AiOperation;
  status: string;
  preview: string;
  /** Đúng những gì rời khỏi máy chủ, sau khi định danh đã được thay bằng chỗ giữ. */
  prompt_sent: string;
  blocks_sent: number[];
  blocks_skipped: number[];
}

export type ImportFormat = "notion" | "word" | "markdown" | "csv";
export type ColumnKind = "text" | "number" | "date";

export interface ImportPreview {
  columns: Array<{ name: string; kind: ColumnKind }>;
  rows: number;
  sample: string[][];
}

export interface ImportJob {
  id: number;
  status: "pending_preview" | "running" | "done" | "failed" | "cancelled";
  total_items: number;
  done_items: number;
  preview: ImportPreview | null;
  report: { skipped?: string[] } | null;
  error: string | null;
}

export interface PageVersion {
  id: number;
  created_at: string;
  session_id: number | null;
  restored_from: number | null;
  authors: number[];
  blocks: string[];
}

/** Một dòng khác biệt giữa hai phiên bản; `kind` quyết định các trường còn lại. */
export type BlockChange =
  | { kind: "added"; block_key: string; position: number; content: string }
  | { kind: "removed"; block_key: string; position: number; content: string }
  | { kind: "modified"; block_key: string; position: number; before: string; after: string }
  | { kind: "moved"; block_key: string; from: number; to: number; content: string };

export interface TemplateSummary {
  id: number;
  title: string;
}

export const api = {
  login: (subject: string) => request<{ token: string }>("POST", "/api/auth/login", { subject }),
  me: (token?: string) => request<{ id: number }>("GET", "/api/auth/me", undefined, token),
  logout: () => request<void>("POST", "/api/auth/logout"),

  workspaces: () =>
    request<{ workspaces: Workspace[] }>("GET", "/api/workspaces").then((r) => r.workspaces),
  createWorkspace: (name: string) => request<Workspace>("POST", "/api/workspaces", { name }),

  rootPages: (workspace: number) =>
    request<{ pages: PageNode[] }>("GET", `/api/workspaces/${workspace}/pages`).then(
      (r) => r.pages,
    ),
  trashedPages: (workspace: number) =>
    request<{ pages: Array<{ id: number; title: string }> }>(
      "GET",
      `/api/workspaces/${workspace}/trash`,
    ).then((r) => r.pages),
  createRootPage: (workspace: number, title: string) =>
    request<PageNode>("POST", `/api/workspaces/${workspace}/pages`, { title }),

  subtree: (page: number) =>
    request<{ pages: PageNode[] }>("GET", `/api/pages/${page}/tree`).then((r) => r.pages),
  createChild: (page: number, title: string) =>
    request<PageNode>("POST", `/api/pages/${page}/children`, { title }),
  movePage: (page: number, parent: number | null) =>
    request<PageNode>("POST", `/api/pages/${page}/move`, { parent }),
  trashPage: (page: number) => request<{ trashed: number }>("DELETE", `/api/pages/${page}/trash`),
  restorePage: (page: number) =>
    request<{ restored: number }>("POST", `/api/pages/${page}/restore`),

  /** Bộ dựng sơ đồ không gian này cho dùng, và PlantUML có đang bật không. */
  diagramSettings: (workspace: number) =>
    request<{ plantuml_enabled: boolean; engines: string[]; can_configure: boolean }>(
      "GET",
      `/api/workspaces/${workspace}/diagram-settings`,
    ),
  setPlantumlEnabled: (workspace: number, enabled: boolean) =>
    request<{ plantuml_enabled: boolean; engines: string[] }>(
      "PUT",
      `/api/workspaces/${workspace}/diagram-settings`,
      { plantuml_enabled: enabled },
    ),
  /**
   * Dựng một sơ đồ PlantUML ở máy chủ (tiến trình riêng, có hạn thời gian).
   *
   * Mermaid **không** đi qua đây: nó dựng ngay trên máy người dùng nên nội dung sơ đồ Mermaid
   * không rời máy.
   */
  renderPlantuml: (page: number, source: string) =>
    request<{ svg?: string; error?: string }>("POST", `/api/pages/${page}/diagrams/render`, {
      source,
    }),

  /**
   * Xin một bản nháp từ mô hình. Trang **không** đổi: máy chủ chỉ lưu bản xem trước.
   *
   * Văn bản đi qua lớp che định danh trước khi rời máy chủ, và `prompt_sent` là đúng những
   * gì đã gửi đi, để kiểm chứng được chứ không phải tin lời.
   */
  suggest: (
    page: number,
    operation: AiOperation,
    blockIds: number[],
    targetLanguage?: string,
  ) =>
    request<AiSuggestion>("POST", `/api/pages/${page}/ai/suggestions`, {
      operation,
      block_ids: blockIds,
      target_language: targetLanguage ?? null,
    }),
  acceptSuggestion: (page: number, suggestion: number) =>
    request<{ status: string; edit_id: number; inserted_block_ids: number[] }>(
      "POST",
      `/api/pages/${page}/ai/suggestions/${suggestion}/accept`,
    ),
  rejectSuggestion: (page: number, suggestion: number) =>
    request<{ status: string }>(
      "POST",
      `/api/pages/${page}/ai/suggestions/${suggestion}/reject`,
    ),
  undoAiEdit: (page: number, edit: number) =>
    request<{ status: string; removed_block_ids: number[] }>(
      "POST",
      `/api/pages/${page}/ai/edits/${edit}/undo`,
    ),

  /**
   * Bắt đầu nhập một tệp vào làm trang con. Thân yêu cầu là byte thô của tệp, đúng như
   * `crates/server/src/search_data/import.rs` đọc.
   *
   * CSV trả về `pending_preview` kèm kiểu cột đã đoán, chờ người dùng xác nhận; các định
   * dạng khác chạy ngay ở tiến trình nền.
   */
  startImport: async (page: number, format: ImportFormat, file: File) => {
    const bytes = await file.arrayBuffer();
    const name = encodeURIComponent(file.name);
    return sendBytes<ImportJob>(
      `/api/pages/${page}/imports?format=${format}&name=${name}`,
      bytes,
    );
  },
  importStatus: (job: number) => request<ImportJob>("GET", `/api/imports/${job}`),
  confirmImport: (job: number, columns: ColumnKind[]) =>
    request<{ id: number; status: string }>("POST", `/api/imports/${job}/confirm`, {
      columns,
    }),
  cancelImport: (job: number) =>
    request<{ id: number; status: string }>("POST", `/api/imports/${job}/cancel`),

  /** Các đợt sửa đã chốt của một trang, cũ trước mới sau. */
  versions: (page: number) =>
    request<{ versions: PageVersion[] }>("GET", `/api/pages/${page}/collab/versions`).then(
      (r) => r.versions,
    ),
  compareVersions: (page: number, from: number, to: number) =>
    request<{ changes: BlockChange[] }>(
      "GET",
      `/api/pages/${page}/collab/versions/diff?from=${from}&to=${to}`,
    ).then((r) => r.changes),
  /** Khôi phục tạo một phiên bản mới mang nội dung cũ, nên không mất lịch sử. */
  restoreVersion: (page: number, version: number) =>
    request<{ version: number; restored_from: number; blocks: string[] }>(
      "POST",
      `/api/pages/${page}/collab/versions/${version}/restore`,
    ),

  /** Liên kết đi ra từ một trang, kèm tiêu đề hiện hành của trang đích. */
  outgoingLinks: (page: number) =>
    request<{ links: LinkTarget[] }>("GET", `/api/pages/${page}/links`).then((r) => r.links),
  /** Trang nào trỏ tới trang này; máy chủ đã lọc theo quyền xem của người đang xem. */
  backlinks: (page: number) => request<PageRef[]>("GET", `/api/pages/${page}/backlinks`),
  createLink: (page: number, target: number) =>
    request<{ source_id: number; target_id: number; title: string }>(
      "POST",
      `/api/pages/${page}/links`,
      { target },
    ),

  /** Mẫu của không gian; máy chủ tự dựng bộ mẫu sinh viên nếu chưa có mẫu nào. */
  templates: (workspace: number) =>
    request<{ templates: TemplateSummary[] }>(
      "GET",
      `/api/workspaces/${workspace}/templates`,
    ).then((r) => r.templates),
  /** Tạo trang mới từ một mẫu; máy chủ sao chép cả cây và điền ngày, người tạo. */
  instantiateTemplate: (template: number, parent?: number | null) =>
    request<{ page: number; skipped: number; message: string }>(
      "POST",
      `/api/pages/${template}/instantiate`,
      { parent: parent ?? null },
    ),
  markTemplate: (page: number, isTemplate: boolean) =>
    request<{ page: number; is_template: boolean; marked: number }>(
      "POST",
      `/api/pages/${page}/template`,
      { is_template: isTemplate },
    ),

  blocks: (page: number) =>
    request<{ blocks: ServerBlock[] }>("GET", `/api/pages/${page}/content`).then(
      (r) => r.blocks,
    ),
  createBlock: (
    page: number,
    block: DraftBlock & { parent_block_id?: number | null; after?: number | null },
  ) =>
    request<ServerBlock>("POST", `/api/pages/${page}/content`, {
      type: block.type,
      content: block.content,
      props: block.props,
      parent_block_id: block.parent_block_id ?? null,
      after: block.after ?? null,
    }),
  updateBlock: (page: number, block: number, patch: Partial<DraftBlock>) =>
    request<ServerBlock>("PATCH", `/api/pages/${page}/content/${block}`, patch),
  deleteBlock: (page: number, block: number) =>
    request<{ removed: number }>("DELETE", `/api/pages/${page}/content/${block}`),

  /**
   * Tải một tệp lên kho tệp của trang. Thân yêu cầu là byte thô, tên tệp đi ở `x-filename`,
   * đúng như `crates/server/src/pages/attachments.rs` đọc. Trả về tham chiếu
   * `/api/attachments/<id>` để nội dung trang chỉ giữ tham chiếu, không giữ dữ liệu ảnh.
   */
  uploadAttachment: async (page: number, file: File): Promise<string> => {
    let response: Response;
    try {
      response = await fetch(`/api/pages/${page}/attachments`, {
        method: "POST",
        headers: {
          "content-type": file.type || "application/octet-stream",
          // Tên tệp có thể mang chữ Việt có dấu, mà tiêu đề HTTP chỉ nhận ASCII.
          "x-filename": encodeURIComponent(file.name),
          ...(storedToken() ? { authorization: `Bearer ${storedToken()}` } : {}),
        },
        body: file,
      });
    } catch {
      throw new NetworkError();
    }
    const text = await response.text();
    const payload = text ? (JSON.parse(text) as { reference?: string; error?: string }) : null;
    if (!response.ok) {
      throw new ApiError(response.status, payload?.error ?? response.statusText);
    }
    if (!payload?.reference) throw new ApiError(response.status, "Máy chủ không trả tham chiếu tệp");
    return payload.reference;
  },

  search: (workspace: number, query: string) =>
    request<{ results: SearchHit[] }>(
      "GET",
      `/api/workspaces/${workspace}/search?q=${encodeURIComponent(query)}`,
    ).then((r) => r.results),

  /** `markdown` và `html` trả nội dung ở `content`; `pdf` trả base64 ở `content_base64`. */
  exportPage: (page: number, format: "markdown" | "html" | "pdf") =>
    request<{ format: string; content?: string; content_base64?: string }>(
      "GET",
      `/api/pages/${page}/export/${format}`,
    ),
};
