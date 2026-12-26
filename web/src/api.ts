import { aiHeaders, needsAiHeaders } from "./aiSettings";
import { recall, remember, setOffline } from "./offline";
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
        // Khoá AI riêng của người dùng (nếu có) chỉ đi kèm hai đường gọi mô hình.
        ...(needsAiHeaders(method, path) ? aiHeaders() : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    // Mất mạng: đọc thì trả bản đã lưu trên máy (nếu có), ghi thì báo lỗi như cũ.
    if (method === "GET") {
      const cached = await recall(path).catch(() => undefined);
      if (cached) {
        setOffline(true, cached.at);
        return cached.value as T;
      }
    }
    setOffline(true);
    throw new NetworkError();
  }
  setOffline(false);
  const value = await read<T>(response);
  if (method === "GET") void remember(path, value).catch(() => undefined);
  return value;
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
          : statusMessage(response.status);
    throw new ApiError(response.status, detail);
  }
  return payload as T;
}

/**
 * Câu tiếng Việt cho mã lỗi HTTP khi máy chủ (hoặc proxy đứng trước nó) không gửi kèm lý do.
 * `statusText` của trình duyệt là tiếng Anh, và rỗng hẳn trên HTTP/2.
 */
export function statusMessage(status: number): string {
  if (status === 401) return "Phiên đăng nhập đã hết. Đăng nhập lại để tiếp tục.";
  if (status === 403) return "Bạn không có quyền làm việc này.";
  if (status === 404) return "Không tìm thấy mục này. Có thể nó đã bị xoá.";
  if (status === 413) return "Tệp quá lớn để tải lên.";
  if (status === 429) return "Bạn thao tác hơi nhanh. Đợi một chút rồi thử lại.";
  if (status >= 500) return "Máy chủ đang gặp sự cố. Thử lại sau ít phút.";
  return `Yêu cầu không thành công (mã ${status}). Thử lại.`;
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
  /** Trang này là một bảng dữ liệu (hàng của bảng không hiện trong cây). */
  is_database?: boolean;
  /** Vai trò của người đang xem trên trang này; quyết định nút nào hiện ở thanh bên. */
  role?: PageRole;
  /** Chỉ ở trang ngoài cùng: mở cho mọi thành viên không gian (mục "Không gian chung"). */
  shared_with_workspace?: boolean;
  /** Chỉ ở trang ngoài cùng: do chính người đang xem tạo. */
  mine?: boolean;
}

export interface SearchHit {
  page_id: number;
  title: string;
  excerpt: string | null;
  score: number;
  /** Đoạn khớp nhất trong trang (mở kết quả thì cuộn tới và nháy sáng); `null` khi chỉ khớp theo tên. */
  passage?: { block_id: number; text: string; marks: Array<[number, number]>; score: number } | null;
}

/** Một trang được nhắc tới ở chỗ khác: chỉ cần định danh và tiêu đề hiện hành. */
export interface PageRef {
  id: number;
  title: string;
  /** Trang là một bảng dữ liệu (chọn được làm đích của cột quan hệ). */
  is_database?: boolean;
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
  /** Khối chữ đầu tiên của mẫu, làm mô tả trên thẻ. */
  description?: string | null;
  /** Số trang con đi kèm mẫu. */
  children?: number;
  /** Nhóm của mẫu (Công việc, Học tập…); mẫu người dùng tự đánh dấu thì không có. */
  category?: string | null;
}

/** Bốn vai trò trên một trang, xếp theo quyền tăng dần. */
export type PageRole = "viewer" | "commenter" | "editor" | "owner";

export interface PageGrant {
  id: number;
  /** Định danh tài khoản ở tầng xác thực; ở chế độ phát triển là `dev:<tên>`. */
  subject: string;
  role: PageRole;
}

export interface PagePermissions {
  /** Trang đang thừa hưởng quyền từ trang cha, hay đã đặt quyền riêng. */
  inherit: boolean;
  /** Quyền cấp riêng ngay trên trang này. */
  grants: PageGrant[];
  /**
   * Những người mở được trang mà không chỉ nhờ quyền chung: cấp riêng ở đây (`explicit`) hoặc
   * thừa hưởng từ trang cha, và mọi khách. Vai trò là vai trò đang có hiệu lực.
   */
  people?: Array<PageGrant & { guest: boolean; explicit: boolean }>;
  /** Trang cha, nếu có. */
  parent?: { id: number; title: string } | null;
  /** Quyền chung đặt ngay trên trang này (`null`: chưa đặt). */
  member_role?: PageRole | null;
  /** Quyền chung đang áp dụng: của trang này, hoặc thừa hưởng từ trang tổ tiên `from_title`. */
  general?: { role: PageRole; from_page_id: number; from_title: string; inherited: boolean } | null;
  /** Số thành viên không gian (không kể khách) — những người quyền chung mở cho. */
  member_count?: number;
}

/** Khách: vào không gian chỉ nhờ lời mời xem trang; chỉ thấy trang được mời. */
export type WorkspaceRole = "admin" | "member" | "guest";

/** Một lời mời đang chờ: vào không gian, hoặc xem một trang (khi có `page_id`). */
export interface Invitation {
  id: number;
  /** Người được mời: email (bản mạng) hoặc tên đăng nhập. */
  subject: string;
  workspace_id: number;
  workspace_name: string;
  workspace_role: WorkspaceRole;
  page_id: number | null;
  page_title: string | null;
  page_role: PageRole | null;
  /** Định danh của người mời. */
  invited_by: string;
  created_at: string;
}

export type InviteResult =
  | { status: "invited"; invitation: Invitation }
  /** Người đã ở trong không gian: được cấp quyền trang ngay, không cần chấp nhận. */
  | { status: "granted"; user: number; role: PageRole };

export type AutomationTrigger = { type: "row_created" } | { type: "cell_changed"; column: number; to?: unknown; from?: unknown };
export type AutomationAction =
  | { type: "set_cell"; column: number; value: unknown }
  | { type: "notify"; user?: number; person_column?: number; message?: string };

export interface AutomationInput {
  name: string;
  trigger: AutomationTrigger;
  actions: AutomationAction[];
}

export interface Automation extends AutomationInput {
  id: number;
  enabled: boolean;
  last_run_at: string | null;
  run_count: number;
  last_error: string | null;
}

export interface ApiToken {
  id: number;
  name: string;
  prefix?: string;
  scope: "read" | "write";
  created_at?: string;
  last_used_at?: string | null;
}

export interface WebhookInfo {
  id: number;
  url: string;
  events: string[];
  active: boolean;
  last_status: number | null;
  last_error: string | null;
  last_delivery_at: string | null;
  consecutive_failures: number;
}

export interface Backup {
  id: number;
  label: string;
  created_at: string;
  page_count: number;
  size_bytes: number;
  created_by?: string;
}

export interface ApprovalItem {
  id: number;
  status: "pending" | "approved" | "returned" | "cancelled";
  reason: string | null;
  requested_by: number;
  requested_by_name: string;
  reviewer: number;
  reviewer_name: string;
  requested_at: string;
  decided_at: string | null;
}

export interface ApprovalState {
  signature: string;
  current: ApprovalItem | null;
  history: ApprovalItem[];
  /** Đã có bản được duyệt và nội dung hiện tại vẫn đúng bản đó. */
  approved_and_unchanged: boolean;
}

export interface PendingApproval {
  id: number;
  page_id: number;
  title: string;
  workspace_id: number;
  requested_by_name: string;
  requested_at: string;
}

export interface Publication {
  published: boolean;
  token?: string;
  /** Đường dẫn công khai, tương đối so với địa chỉ ứng dụng. */
  url?: string;
  published_at?: string;
  pii_acknowledged?: boolean;
  /** Trang công khai hỏi mật khẩu (máy chủ chỉ giữ chuỗi băm, không bao giờ trả mật khẩu). */
  has_password?: boolean;
  /** Ngày hết hạn `YYYY-MM-DD` (hết ngày đó theo giờ Việt Nam), nếu có. */
  expires_on?: string | null;
  expired?: boolean;
}

/** Trường vắng = giữ nguyên; `null` = bỏ; có giá trị = đặt. */
export interface PublicationAccess {
  password?: string | null;
  expires_on?: string | null;
}

export interface PiiFinding {
  kind: string;
  count: number;
  /** Mẫu đã che bớt, không phải giá trị gốc. */
  examples: string[];
}

export type PublishResult = { ok: true; publication: Publication } | { ok: false; findings: PiiFinding[] };

export interface AuditEvent {
  id: number;
  page_id: number | null;
  page_title: string | null;
  actor_id: number;
  actor: string;
  action: string;
  detail: Record<string, unknown>;
  at: string;
}

export interface WorkspaceMember {
  id: number;
  subject: string;
  role: WorkspaceRole;
}

/** Kiểu cột của bảng dữ liệu (khác `ColumnKind` của màn nhập CSV, chỉ có ba kiểu). */
export type DbColumnKind = "text" | "number" | "checkbox" | "date" | "select" | "relation" | "person" | "rollup" | "formula";

/** Đặt một hàng hay cột ngay trước (`before`) hoặc ngay sau (`after`) hàng/cột khác. */
export type DbPlace = { before?: number; after?: number };

export interface DbColumn {
  id: number;
  name: string;
  kind: DbColumnKind;
  required: boolean;
  /** Cấu hình của cột quan hệ / tổng hợp / công thức. */
  config?: Record<string, unknown>;
}

export type DbCondition = { column: number; op: string; value?: unknown };
export type DbFilter = { all: DbFilter[] } | { any: DbFilter[] } | DbCondition;

export interface DbView {
  id: number;
  name: string;
  kind: "table" | "kanban" | "list" | "calendar" | "gallery" | "timeline";
  group_by: number | null;
  /** Cột ngày đặt hàng lên lịch / dòng thời gian. */
  date_column?: number | null;
  /** Cột ngày kết thúc của dòng thời gian. */
  end_column?: number | null;
  hidden_columns: number[];
  column_order: number[];
  filter: DbFilter | null;
  sorts: Array<{ column: number; descending?: boolean }>;
}

export interface DbTable {
  table: number;
  columns: DbColumn[];
  views: DbView[];
}

export interface DbRow {
  id: number;
  title: string;
  table: number;
  trashed: boolean;
  /** Khoá là id cột dạng chuỗi. */
  cells: Record<string, unknown>;
}

export interface DbViewRows {
  view: DbView;
  visible_columns: DbColumn[];
  count: number;
  rows: DbRow[];
  next_cursor: string | null;
  groups: Array<{ value: unknown; count: number }> | null;
}

export interface PageComment {
  id: number;
  author_id: number;
  author_name: string;
  /** "HH:MM DD/MM" theo giờ Việt Nam. */
  created: string;
  content: string;
  resolved: boolean;
  mentions: number[];
  /** Khối được nhận xét; `null` nếu nhận xét chung hoặc khối đã bị xoá. */
  block_id: number | null;
  anchor_text: string;
  anchor_lost: boolean;
}

export interface AppNotification {
  id: number;
  page_id: number;
  comment_id: number | null;
  page_title: string;
  author: string | null;
  excerpt: string | null;
  /** Lời nhắn của luật tự động; không có thì là thông báo nhắc tên. */
  message?: string | null;
  read: boolean;
  created_at: string;
}

/** Phạm vi khung chat AI được phép đọc, hẹp tới rộng. */
export type ChatScope = "page" | "workspace" | "all";

export interface ChatSource {
  n: number;
  page_id: number;
  title: string;
  workspace_id: number;
  workspace: string;
}

/** Một đoạn tìm được: nguyên một khối của trang, kèm vị trí (UTF-16) các chữ khớp câu hỏi. */
export interface ChatPassage {
  /** Id khối để mở trang và cuộn tới; `null` với dòng ô của hàng bảng dữ liệu. */
  block_id: number | null;
  text: string;
  score: number;
  marks: Array<[number, number]>;
}

/** Một trang tìm được, theo thứ tự của tầng truy xuất (như ô tìm kiếm). */
export interface ChatResult {
  page_id: number;
  title: string;
  workspace_id: number;
  workspace: string;
  /** Điểm truy xuất; `null` khi chỉ đọc trang đang mở. */
  score: number | null;
  passages: ChatPassage[];
}

export interface ChatReply {
  /** Các đoạn tìm được — giao diện hiện cái này. */
  results: ChatResult[];
  answer: string;
  scope: ChatScope;
  /** Có nguồn nào trong phạm vi nói tới câu hỏi không — máy chủ tự tính, không suy từ mô hình. */
  found: boolean;
  /** Phạm vi rộng hơn để xin phép người dùng, khi phạm vi hiện tại chưa có câu trả lời. */
  suggest_scope: ChatScope | null;
  sources: ChatSource[];
  /** Nguyên văn phần đã gửi tới mô hình, sau khi che định danh. */
  prompt_sent: string;
  /**
   * Rào chắn đầu ra: loại định danh nhạy cảm đã bị che một phần trong phần hiện ra (`withheld`),
   * và loại câu hỏi đòi xem (`asked`). Tên tiếng Việt, ví dụ "Số căn cước công dân".
   */
  guardrail?: { withheld: string[]; asked: string[] };
}

/**
 * Trạng thái Copilot: mô hình thật (Gemma, hoặc công cụ AI dòng lệnh đã đăng nhập trên máy chủ),
 * mô hình giả để chạy thử, hay chưa cấu hình.
 */
export interface AiStatus {
  kind: "model" | "fake" | "none";
  model?: string;
  ready: boolean;
  /** Có khi máy chủ dùng Claude Code / Codex / Gemini CLI đã đăng nhập trên máy. */
  cli?: "claude" | "codex" | "gemini";
  /** `null`: công cụ không cho biết đã đăng nhập chưa (Gemini CLI). */
  signed_in?: boolean | null;
  /** Lệnh đăng nhập để người vận hành chạy trên máy chủ. */
  login?: string;
  /** Dùng dịch vụ AI bằng khoá riêng của người dùng (chỉ ở trình duyệt, máy chủ không báo). */
  own?: "anthropic" | "openai" | "gemini";
}

export const api = {
  aiStatus: () => request<AiStatus>("GET", "/api/ai/status"),
  /** Nạp sẵn mô hình (máy chạy mô hình tự tắt khi không dùng); trả về ngay. */
  aiWarmup: () => request<{ started: boolean }>("POST", "/api/ai/warmup", {}),
  login: (subject: string) => request<{ token: string }>("POST", "/api/auth/login", { subject }),
  /** Đổi ID token của Firebase lấy phiên của máy chủ (bản đưa lên mạng). */
  loginWithFirebase: (idToken: string) =>
    request<{ token: string }>("POST", "/api/auth/login", { id_token: idToken }),
  me: (token?: string) => request<{ id: number }>("GET", "/api/auth/me", undefined, token),
  logout: () => request<void>("POST", "/api/auth/logout"),

  workspaces: () =>
    request<{ workspaces: Workspace[] }>("GET", "/api/workspaces").then((r) => r.workspaces),
  createWorkspace: (name: string) => request<Workspace>("POST", "/api/workspaces", { name }),

  rootPages: (workspace: number) =>
    request<{ pages: PageNode[] }>("GET", `/api/workspaces/${workspace}/pages`).then(
      (r) => r.pages,
    ),
  sharedPages: (workspace: number) =>
    request<{ pages: PageNode[] }>("GET", `/api/workspaces/${workspace}/shared`).then(
      (r) => r.pages,
    ),
  /** Tệp nén cả không gian (chỉ phần mình xem được) và số trang bị loại vì ngoài quyền. */
  exportWorkspace: async (workspace: number): Promise<{ blob: Blob; excluded: number }> => {
    const token = storedToken();
    let response: Response;
    try {
      response = await fetch(`/api/workspaces/${workspace}/export`, {
        headers: token ? { authorization: `Bearer ${token}` } : {},
      });
    } catch {
      throw new NetworkError();
    }
    if (!response.ok) await read(response);
    return { blob: await response.blob(), excluded: Number(response.headers.get("x-excluded-pages") ?? 0) };
  },
  trashedPages: (workspace: number) =>
    request<{ pages: Array<{ id: number; title: string }> }>(
      "GET",
      `/api/workspaces/${workspace}/trash`,
    ).then((r) => r.pages),
  /** Trang ngoài cùng mới: mặc định mở cho cả không gian; `isPrivate` thì chỉ người tạo thấy. */
  createRootPage: (workspace: number, title: string, isPrivate = false) =>
    request<PageNode>("POST", `/api/workspaces/${workspace}/pages`, { title, private: isPrivate }),

  subtree: (page: number) =>
    request<{ pages: PageNode[] }>("GET", `/api/pages/${page}/tree`).then((r) => r.pages),
  createChild: (page: number, title: string) =>
    request<PageNode>("POST", `/api/pages/${page}/children`, { title }),
  movePage: (page: number, parent: number | null) =>
    request<PageNode>("POST", `/api/pages/${page}/move`, { parent }),
  trashPage: (page: number) => request<{ trashed: number }>("DELETE", `/api/pages/${page}/trash`),
  restorePage: (page: number) =>
    request<{ restored: number }>("POST", `/api/pages/${page}/restore`),

  /** Bảng dữ liệu nằm ở một trang: id bảng chính là id trang. Trang thường trả 404. */
  database: (table: number) => request<DbTable>("GET", `/api/databases/${table}`),
  createDatabase: (page: number, columns: Array<{ name: string; kind: DbColumnKind }>) =>
    request<DbTable>("POST", `/api/pages/${page}/database`, { columns }),
  /** `before` / `after`: chèn cột ngay trước / ngay sau cột đó; không có thì thêm vào cuối. */
  addColumn: (table: number, column: { name: string; kind: DbColumnKind; config?: Record<string, unknown> } & DbPlace) =>
    request<DbColumn>("POST", `/api/databases/${table}/columns`, column),
  /** Đổi kiểu cột làm mất giá trị thì máy chủ trả 409 kèm danh sách; gửi lại với `confirm`. */
  updateColumn: (table: number, column: number, change: { name?: string; kind?: DbColumnKind; config?: Record<string, unknown> } & DbPlace, confirm = false) =>
    request<DbColumn>(
      "PATCH",
      `/api/databases/${table}/columns/${column}${confirm ? "?confirm=true" : ""}`,
      { ...change, confirm },
    ),
  deleteColumn: (table: number, column: number, confirm = false) =>
    request<{ deleted: number }>(
      "DELETE",
      `/api/databases/${table}/columns/${column}${confirm ? "?confirm=true" : ""}`,
    ),
  /** `before` / `after`: chèn hàng ngay trên / ngay dưới hàng đó (khi gửi kèm `updateRow` là dời hàng). */
  addRow: (table: number, row: { title?: string; cells?: Record<string, unknown>; view?: number; group?: unknown } & DbPlace) =>
    request<DbRow>("POST", `/api/databases/${table}/rows`, row),
  updateRow: (table: number, row: number, change: { title?: string; cells?: Record<string, unknown>; view?: number; group?: unknown } & DbPlace) =>
    request<DbRow>("PATCH", `/api/databases/${table}/rows/${row}`, change),
  createView: (table: number, view: Partial<Omit<DbView, "id">>) =>
    request<DbView>("POST", `/api/databases/${table}/views`, view),
  updateView: (table: number, view: number, change: Partial<Omit<DbView, "id">>) =>
    request<DbView>("PATCH", `/api/databases/${table}/views/${view}`, change),
  viewRows: (table: number, view: number) =>
    request<DbViewRows>("GET", `/api/databases/${table}/views/${view}/rows?limit=200`),

  comments: (page: number, includeResolved = false) =>
    request<{ comments: PageComment[] }>(
      "GET",
      `/api/pages/${page}/collab/comments${includeResolved ? "?include_resolved=true" : ""}`,
    ).then((r) => r.comments),
  addComment: (page: number, comment: { content: string; block_id?: number; mentions: number[] }) =>
    request<{ id: number }>("POST", `/api/pages/${page}/collab/comments`, comment),
  resolveComment: (page: number, comment: number, resolved: boolean) =>
    request<{ id: number; resolved: boolean }>(
      "POST",
      `/api/pages/${page}/collab/comments/${comment}/resolution`,
      { resolved },
    ),
  /** Người nhắc tên được: chỉ người có quyền xem trang (máy chủ lọc bằng hàm kiểm quyền chung). */
  /** Nhắc tên một người ngay trong nội dung trang (tạo thông báo cho họ). */
  mentionInPage: (page: number, user: number) =>
    request<{ mentioned: number }>("POST", `/api/pages/${page}/collab/mentions`, { user }),
  mentionCandidates: (page: number, q: string) =>
    request<{ candidates: Array<{ id: number; name: string }> }>(
      "GET",
      `/api/pages/${page}/collab/mention-candidates?q=${encodeURIComponent(q)}`,
    ).then((r) => r.candidates),
  notifications: () =>
    request<{ count: number; unread: number; notifications: AppNotification[] }>("GET", "/api/notifications"),
  /** Mở thông báo — đồng thời đánh dấu đã đọc. */
  openNotification: (id: number) =>
    request<{ page_id: number; comment_id: number | null }>("GET", `/api/notifications/${id}`),

  renamePage: (page: number, title: string) =>
    request<{ id: number; title: string }>("PATCH", `/api/pages/${page}/title`, { title }),

  chat: (input: { question: string; scope: ChatScope; page?: number; workspace?: number }) =>
    request<ChatReply>("POST", "/api/ai/chat", input),

  /** Tiêu đề và **vai trò của người đang xem** trên trang, để giao diện biết được làm gì. */
  page: (page: number) =>
    request<{ id: number; title: string; role: PageRole; workspace_id?: number }>("GET", `/api/pages/${page}`),
  /** Nhật ký kiểm toán của không gian (chỉ quản trị viên). `before` là mã sự kiện cuối của trang trước. */
  audit: (workspace: number, query: { action?: string; before?: number; limit?: number } = {}) => {
    const params = new URLSearchParams();
    if (query.action) params.set("action", query.action);
    if (query.before) params.set("before", String(query.before));
    if (query.limit) params.set("limit", String(query.limit));
    const text = params.toString();
    return request<{ events: AuditEvent[]; next_before: number | null }>(
      "GET",
      `/api/workspaces/${workspace}/audit${text ? `?${text}` : ""}`,
    );
  },
  /** Tải CSV: cần tiêu đề Authorization nên không dùng được liên kết thường. */
  auditCsv: async (workspace: number): Promise<Blob> => {
    const token = storedToken();
    const response = await fetch(`/api/workspaces/${workspace}/audit/export`, {
      headers: token ? { authorization: `Bearer ${token}` } : {},
    });
    if (!response.ok) throw new ApiError(response.status, await response.text());
    return response.blob();
  },
  /** Trạng thái xuất bản công khai của trang (chỉ chủ trang). */
  publication: (page: number) => request<Publication>("GET", `/api/pages/${page}/publication`),
  /**
   * Xuất bản. Máy chủ kiểm tra PII trước: có định danh thì trả 409 kèm danh sách, nên không đi qua
   * `request` (nó bỏ mất phần thân JSON của lỗi).
   */
  publish: async (page: number, allowPii = false, access: PublicationAccess = {}): Promise<PublishResult> => {
    const token = storedToken();
    let response: Response;
    try {
      response = await fetch(`/api/pages/${page}/publication`, {
        method: "POST",
        headers: { "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}) },
        body: JSON.stringify({ allow_pii: allowPii, ...access }),
      });
    } catch {
      throw new NetworkError();
    }
    if (response.status === 409) {
      const body = (await response.json().catch(() => ({}))) as { findings?: PiiFinding[] };
      return { ok: false, findings: body.findings ?? [] };
    }
    return { ok: true, publication: await read<Publication>(response) };
  },
  unpublish: (page: number) => request<Publication>("DELETE", `/api/pages/${page}/publication`),
  /** Đặt/bỏ mật khẩu và ngày hết hạn của bản đã xuất bản (chỉ chủ trang). */
  setPublicationAccess: (page: number, access: PublicationAccess) =>
    request<Publication>("PATCH", `/api/pages/${page}/publication`, access),
  /** Trạng thái duyệt tài liệu của trang: yêu cầu đang chờ, lịch sử, và mã băm nội dung hiện tại. */
  approval: (page: number) => request<ApprovalState>("GET", `/api/pages/${page}/approval`),
  submitApproval: (page: number, reviewer: number) =>
    request<{ status: string }>("POST", `/api/pages/${page}/approval`, { reviewer }),
  cancelApproval: (page: number) => request<{ status: string }>("DELETE", `/api/pages/${page}/approval`),
  /**
   * Quyết định của người duyệt, kèm mã băm nội dung họ đã xem. Trang bị sửa sau đó thì máy chủ trả
   * 409 kèm mã mới: không đi qua `request` vì nó bỏ mất phần thân JSON của lỗi.
   */
  decideApproval: async (
    page: number,
    decision: "approve" | "return",
    reason: string,
    signature: string,
  ): Promise<{ ok: true } | { ok: false; signature: string }> => {
    const token = storedToken();
    let response: Response;
    try {
      response = await fetch(`/api/pages/${page}/approval/decision`, {
        method: "POST",
        headers: { "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}) },
        body: JSON.stringify({ decision, reason, signature }),
      });
    } catch {
      throw new NetworkError();
    }
    if (response.status === 409) {
      const body = (await response.json().catch(() => ({}))) as { signature?: string };
      return { ok: false, signature: body.signature ?? "" };
    }
    await read<unknown>(response);
    return { ok: true };
  },
  pendingApprovals: () => request<{ approvals: PendingApproval[] }>("GET", "/api/approvals/pending"),
  /** Sao lưu cả không gian (chỉ quản trị viên). */
  backups: (workspace: number) => request<{ backups: Backup[]; limit: number }>("GET", `/api/workspaces/${workspace}/backups`),
  createBackup: (workspace: number, label: string) =>
    request<Backup>("POST", `/api/workspaces/${workspace}/backups`, { label }),
  deleteBackup: (workspace: number, backup: number) =>
    request<{ deleted: number }>("DELETE", `/api/workspaces/${workspace}/backups/${backup}`),
  /** Phục hồi dựng bản sao lưu thành trang mới, không ghi đè gì. */
  restoreBackup: (workspace: number, backup: number) =>
    request<{ root_page: number; pages_restored: number }>("POST", `/api/workspaces/${workspace}/backups/${backup}/restore`, {}),
  downloadBackup: async (workspace: number, backup: number): Promise<Blob> => {
    const token = storedToken();
    const response = await fetch(`/api/workspaces/${workspace}/backups/${backup}/download`, {
      headers: token ? { authorization: `Bearer ${token}` } : {},
    });
    if (!response.ok) throw new ApiError(response.status, await response.text());
    return response.blob();
  },
  /** Token API cá nhân: `token` chỉ có trong phản hồi lúc tạo. */
  apiTokens: () => request<{ tokens: ApiToken[] }>("GET", "/api/tokens"),
  createApiToken: (name: string, scope: "read" | "write") =>
    request<ApiToken & { token: string }>("POST", "/api/tokens", { name, scope }),
  revokeApiToken: (id: number) => request<{ revoked: number }>("DELETE", `/api/tokens/${id}`),
  /** Webhook của không gian (chỉ quản trị viên); `secret` chỉ có trong phản hồi lúc tạo. */
  webhooks: (workspace: number) =>
    request<{ webhooks: WebhookInfo[]; events: string[]; limit: number }>("GET", `/api/workspaces/${workspace}/webhooks`),
  createWebhook: (workspace: number, url: string, events: string[]) =>
    request<{ id: number; url: string; secret: string }>("POST", `/api/workspaces/${workspace}/webhooks`, { url, events }),
  deleteWebhook: (workspace: number, id: number) =>
    request<{ deleted: number }>("DELETE", `/api/workspaces/${workspace}/webhooks/${id}`),
  testWebhook: (workspace: number, id: number) =>
    request<{ ok: boolean; status: number | null; error: string | null }>("POST", `/api/workspaces/${workspace}/webhooks/${id}/test`, {}),
  /** Tự động hóa của bảng dữ liệu. Chỉ chủ bảng lập, sửa, xoá; người sửa được bảng xem được danh sách. */
  automations: (table: number) =>
    request<{ automations: Automation[]; limit: number }>("GET", `/api/databases/${table}/automations`),
  createAutomation: (table: number, rule: AutomationInput) =>
    request<Automation>("POST", `/api/databases/${table}/automations`, rule),
  updateAutomation: (table: number, id: number, change: Partial<AutomationInput> & { enabled?: boolean }) =>
    request<Automation>("PATCH", `/api/databases/${table}/automations/${id}`, change),
  deleteAutomation: (table: number, id: number) =>
    request<{ deleted: number }>("DELETE", `/api/databases/${table}/automations/${id}`),
  permissions: (page: number) =>
    request<PagePermissions>("GET", `/api/pages/${page}/permissions`),
  /** Thân yêu cầu là đúng một chuỗi JSON, ví dụ `"editor"`, khớp `PageRole` của máy chủ. */
  grant: (page: number, user: number, role: PageRole) =>
    request<void>("PUT", `/api/pages/${page}/permissions/${user}`, role),
  revoke: (page: number, user: number) =>
    request<void>("DELETE", `/api/pages/${page}/permissions/${user}`),
  /**
   * Cắt thừa hưởng thì máy chủ chụp lại quyền đang có hiệu lực thành cấp quyền riêng của
   * trang, nên không ai mất quyền ngay lúc bấm.
   */
  setInheritance: (page: number, inherit: boolean) =>
    request<{ inherit: boolean }>("PUT", `/api/pages/${page}/inheritance`, { inherit }),
  /** Quyền chung cho mọi thành viên không gian (không kể khách); `null` là chỉ người được mời. */
  setGeneralAccess: (page: number, role: PageRole | null) =>
    request<{ member_role: PageRole | null }>("PUT", `/api/pages/${page}/general-access`, { role }),

  members: (workspace: number) =>
    request<WorkspaceMember[]>("GET", `/api/workspaces/${workspace}/members`),
  addMember: (workspace: number, subject: string, role: WorkspaceRole) =>
    request<WorkspaceMember>("POST", `/api/workspaces/${workspace}/members`, { subject, role }),
  removeMember: (workspace: number, user: number) =>
    request<void>("DELETE", `/api/workspaces/${workspace}/members/${user}`),

  /** Lời mời đang chờ dành cho mình. */
  myInvitations: () =>
    request<{ count: number; invitations: Invitation[] }>("GET", "/api/invitations").then((r) => r.invitations),
  acceptInvitation: (id: number) =>
    request<{ workspace: number; workspace_name: string; page: number | null }>("POST", `/api/invitations/${id}/accept`, {}),
  declineInvitation: (id: number) => request<{ status: string }>("POST", `/api/invitations/${id}/decline`, {}),
  revokeInvitation: (id: number) => request<{ status: string }>("DELETE", `/api/invitations/${id}`),
  /** Quản trị mời người vào không gian; người đó phải chấp nhận mới vào. */
  inviteToWorkspace: (workspace: number, subject: string, role: WorkspaceRole) =>
    request<InviteResult>("POST", `/api/workspaces/${workspace}/invitations`, { subject, role }),
  workspaceInvitations: (workspace: number) =>
    request<Invitation[]>("GET", `/api/workspaces/${workspace}/invitations`),
  /** Chủ trang chia sẻ trang cho một người (kể cả người ngoài không gian) bằng email/tên. */
  inviteToPage: (page: number, subject: string, role: PageRole) =>
    request<InviteResult>("POST", `/api/pages/${page}/invitations`, { subject, role }),
  pageInvitations: (page: number) => request<Invitation[]>("GET", `/api/pages/${page}/invitations`),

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
  /** Thêm các mẫu dựng sẵn còn thiếu vào không gian (không ghi đè mẫu cùng tên đã có). */
  addStarterTemplates: (workspace: number) =>
    request<{ added: number; total: number }>("POST", `/api/workspaces/${workspace}/templates/starter`, {}),
  /** Nhập một mẫu Notion công khai từ link (notion.com/templates/… hoặc *.notion.site/…) thành mẫu. */
  importNotionTemplate: (workspace: number, url: string) =>
    request<{ template: number; title: string; pages: number; databases: number; skipped: string[] }>(
      "POST",
      `/api/workspaces/${workspace}/templates/notion`,
      { url },
    ),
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
    block: DraftBlock & { parent_block_id?: number | null; after?: number | null; first?: boolean },
  ) =>
    request<ServerBlock>("POST", `/api/pages/${page}/content`, {
      type: block.type,
      content: block.content,
      props: block.props,
      parent_block_id: block.parent_block_id ?? null,
      after: block.after ?? null,
      first: block.first ?? false,
    }),
  /** Chuyển khối: ngay sau `after`, hoặc lên đầu cấp (`first`), trong khối cha `parent_block_id`. */
  moveBlock: (
    page: number,
    block: number,
    to: { parent_block_id: number | null; after?: number | null; first?: boolean },
  ) =>
    request<ServerBlock>("POST", `/api/pages/${page}/content/${block}/move`, {
      parent_block_id: to.parent_block_id,
      after: to.after ?? null,
      first: to.first ?? false,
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
