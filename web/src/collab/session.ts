import * as Y from "yjs";

import { applySplice, byteOffset, diffSplice, indexOfByte, merge3, type Splice } from "./text";

/**
 * Một kết nối sửa chung thời gian thực tới một trang (`/api/pages/:page/collab/ws`).
 *
 * Giữ một tài liệu Yjs có cùng cấu trúc với tài liệu máy chủ (`yrs`): một `Text` gốc tên `body`.
 * Hai bên nói chung định dạng update v1, nên chữ gõ ở đâu cũng gộp được theo từng ký tự — hai người
 * gõ cùng một đoạn không mất chữ.
 *
 * Mất mạng: tài liệu giữ nguyên, chữ gõ trong lúc mất kết nối vẫn vào tài liệu (chưa gửi được).
 * Nối lại thì máy chủ gửi trạng thái hiện tại, ta gộp vào rồi gửi lại **toàn bộ** trạng thái của
 * mình; máy chủ gộp được lại bao nhiêu lần cũng không nhân đôi chữ (update của CRDT lũy đẳng).
 *
 * Quyền chỉ xem (hoặc chỉ nhận xét): không bao giờ gửi `update`. Máy chủ vẫn tự kiểm quyền trên
 * từng thay đổi và ngắt kết nối; đây là lớp chặn phía máy khách để người dùng không bị ngắt oan.
 */

export type CollabStatus = "connecting" | "live" | "offline" | "denied";

export interface RosterEntry {
  user_id: number;
  name: string;
  /** Vị trí con trỏ, tính theo byte UTF-8 trong chữ cả trang. */
  anchor: number;
  head: number;
  block: number;
}

export interface SessionHandlers {
  onStatus?: (status: CollabStatus) => void;
  onRoster?: (users: RosterEntry[]) => void;
  /** Chữ cả trang vừa đổi vì người khác (hoặc vì trạng thái máy chủ khi nối). */
  onRemote?: () => void;
  /** Vừa nối được và đã gộp trạng thái máy chủ. */
  onLive?: (first: boolean) => void;
}

const LOCAL = Symbol("local");

/** Đưa một vị trí của chữ cũ qua một thay đổi (`delta` của Yjs); chèn đúng tại chỗ thì đẩy vị trí đi. */
export function mapThrough(delta: Array<{ retain?: number; insert?: unknown; delete?: number }>, index: number): number {
  let old = 0;
  let shift = 0;
  for (const op of delta) {
    if (op.retain !== undefined) {
      old += op.retain;
    } else if (op.insert !== undefined) {
      if (old <= index) shift += typeof op.insert === "string" ? op.insert.length : 1;
    } else if (op.delete !== undefined) {
      if (old + op.delete <= index) shift -= op.delete;
      else if (old < index) shift -= index - old;
      old += op.delete;
    }
    if (old > index && op.insert === undefined) break;
  }
  return index + shift;
}

function toBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

function fromBase64(text: string): Uint8Array {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

export class CollabSession {
  doc!: Y.Doc;
  text!: Y.Text;
  me: number | null = null;
  role: string | null = null;
  status: CollabStatus = "connecting";
  roster: RosterEntry[] = [];
  /** Con trỏ của người khác quy về vị trí UTF-16 hiện tại; tự dời theo mỗi thay đổi của chữ. */
  positions: Array<{ entry: RosterEntry; anchor: number; head: number }> = [];

  private socket: WebSocket | null = null;
  private retry: number | undefined;
  private attempts = 0;
  private stopped = false;
  private everLive = false;
  /** Có thay đổi của mình mà máy chủ chưa chắc đã nhận. */
  private unsent = false;
  private composing = false;
  /** Đời của tài liệu máy chủ mà tài liệu này thuộc về (xem `PageDoc::epoch`). */
  private epoch: string | null = null;
  /** Chữ lúc mất kết nối gần nhất: mốc để gộp 3 bên nếu tài liệu máy chủ đã sang đời mới. */
  private baseline = "";

  constructor(
    private readonly page: number,
    private readonly token: string,
    private readonly handlers: SessionHandlers = {},
  ) {
    this.build();
  }

  private build(): void {
    this.doc?.destroy();
    this.doc = new Y.Doc();
    this.text = this.doc.getText("body");
    this.doc.on("update", (update: Uint8Array, origin: unknown) => {
      if (origin !== LOCAL) return;
      if (this.live && this.canSend) this.send({ type: "update", update: toBase64(update) });
      else this.unsent = true;
    });
    this.text.observe((event, transaction) => {
      // Con trỏ người khác dời theo chữ vừa đổi, để không lệch chỗ cho tới lần họ báo lại.
      for (const position of this.positions) {
        position.anchor = mapThrough(event.delta, position.anchor);
        position.head = mapThrough(event.delta, position.head);
      }
      if (transaction.origin !== LOCAL) this.handlers.onRemote?.();
    });
  }

  /** Đang nối và đã đồng bộ. */
  get live(): boolean {
    return this.status === "live";
  }

  /** Được gửi thay đổi lên không: chỉ người có quyền sửa. */
  get canSend(): boolean {
    return this.role === "editor" || this.role === "owner";
  }

  /** Chữ cả trang hiện tại của tài liệu. */
  get content(): string {
    return this.text.toString();
  }

  open(): void {
    if (typeof WebSocket === "undefined") return;
    const scheme = window.location.protocol === "https:" ? "wss" : "ws";
    const socket = new WebSocket(
      `${scheme}://${window.location.host}/api/pages/${this.page}/collab/ws?token=${encodeURIComponent(this.token)}`,
    );
    this.socket = socket;
    socket.onmessage = (event) => this.receive(String(event.data));
    socket.onclose = (event) => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.baseline = this.content;
      this.roster = [];
      this.positions = [];
      this.handlers.onRoster?.([]);
      if (this.stopped) return;
      // 4403: mất quyền xem — không nối lại. Lỗi mạng thì thử lại thưa dần, không bỏ cuộc.
      if (event.code === 4403) return this.setStatus("denied");
      this.setStatus("offline");
      this.attempts += 1;
      this.retry = window.setTimeout(() => this.open(), Math.min(15_000, 500 * 2 ** this.attempts));
    };
  }

  /** Nối lại ngay (mạng vừa về), bỏ qua thời gian chờ còn lại. */
  reconnectNow(): void {
    if (this.stopped || this.socket || this.status === "denied") return;
    window.clearTimeout(this.retry);
    this.open();
  }

  close(): void {
    this.stopped = true;
    window.clearTimeout(this.retry);
    const socket = this.socket;
    this.socket = null;
    socket?.close();
    this.doc.destroy();
  }

  private setStatus(status: CollabStatus): void {
    if (this.status === status) return;
    this.status = status;
    this.handlers.onStatus?.(status);
  }

  private send(message: unknown): void {
    if (this.socket?.readyState === 1) this.socket.send(JSON.stringify(message));
  }

  private receive(raw: string): void {
    let message: { type?: string; [key: string]: unknown };
    try {
      message = JSON.parse(raw);
    } catch {
      return;
    }
    switch (message.type) {
      case "sync": {
        this.me = typeof message.user_id === "number" ? message.user_id : null;
        this.role = typeof message.role === "string" ? message.role : null;
        this.attempts = 0;
        const before = this.content;
        const epoch = typeof message.epoch === "string" && message.epoch ? message.epoch : null;
        if (this.epoch !== null && epoch !== null && epoch !== this.epoch) {
          // Máy chủ dựng lại tài liệu từ các khối (không còn bản lưu): gộp thẳng sẽ nhân đôi chữ.
          // Bỏ tài liệu cũ, lấy bản máy chủ, rồi gộp 3 bên để chữ gõ lúc mất mạng không mất.
          const mine = this.content;
          const hadUnsent = this.unsent;
          this.build();
          this.applyRemote(String(message.update ?? ""));
          if (hadUnsent && this.canSendRole(message.role)) {
            const merged = merge3(this.baseline, mine, this.content);
            this.unsent = false;
            this.edit(diffSplice(this.content, merged), true);
          }
        } else {
          this.applyRemote(String(message.update ?? ""));
        }
        this.epoch = epoch ?? this.epoch;
        // Gửi lại toàn bộ những gì mình có: chữ gõ lúc mất mạng gộp vào, phần máy chủ đã có thì
        // bị bỏ qua. Chỉ gửi khi thật sự có gì chưa gửi, và chỉ khi được phép.
        if (this.unsent && this.canSend) {
          this.send({ type: "update", update: toBase64(Y.encodeStateAsUpdate(this.doc)) });
        }
        this.unsent = false;
        const first = !this.everLive;
        this.everLive = true;
        this.setStatus("live");
        if (this.composing) this.send({ type: "composing", active: true });
        // Trạng thái nối lần đầu vào tài liệu rỗng cũng là "thay đổi từ xa" với trình soạn thảo.
        if (before !== this.content) this.handlers.onRemote?.();
        this.handlers.onLive?.(first);
        break;
      }
      case "update":
        this.applyRemote(String(message.update ?? ""));
        break;
      case "presence":
        if (Array.isArray(message.users)) {
          this.roster = message.users as RosterEntry[];
          this.positions = this.roster.map((entry) => ({
            entry,
            anchor: indexOfByte(this.content, entry.anchor),
            head: indexOfByte(this.content, entry.head),
          }));
          this.handlers.onRoster?.(this.roster);
        }
        break;
      default:
    }
  }

  private applyRemote(encoded: string): void {
    if (!encoded) return;
    try {
      Y.applyUpdate(this.doc, fromBase64(encoded), "remote");
    } catch {
      // Update hỏng: bỏ qua, lần đồng bộ sau (nối lại) sẽ lấy lại trạng thái đầy đủ.
    }
  }

  private canSendRole(role: unknown): boolean {
    return role === "editor" || role === "owner";
  }

  /** Áp một sửa của người dùng vào tài liệu (và gửi đi nếu đang nối). */
  edit(splice: Splice | null, force = false): void {
    if (!splice) return;
    if (force) this.unsent = true;
    this.doc.transact(() => {
      if (splice.remove > 0) this.text.delete(splice.index, splice.remove);
      if (splice.insert) this.text.insert(splice.index, splice.insert);
    }, LOCAL);
  }

  /** Thay chữ cả trang bằng `next` bằng một sửa nhỏ nhất. */
  setContent(next: string, splice: Splice | null): void {
    if (!splice) return;
    // Phòng hờ: sửa tính trên chuỗi khác với chuỗi hiện có thì không áp, tránh phá tài liệu.
    if (applySplice(this.content, splice) !== next) return;
    this.edit(splice);
  }

  /** Báo vị trí con trỏ/vùng chọn (UTF-16 trong chữ cả trang). */
  cursor(anchor: number, head: number): void {
    if (!this.live) return;
    const content = this.content;
    this.send({
      type: "cursor",
      anchor: byteOffset(content, anchor),
      head: byteOffset(content, head),
    });
  }

  /** Bộ gõ đang ghép chữ: máy chủ giữ thay đổi của người khác lại cho tới khi hết ghép. */
  setComposing(active: boolean): void {
    this.composing = active;
    if (this.live) this.send({ type: "composing", active });
  }

  /** Byte của máy chủ → vị trí UTF-16 trong chữ hiện tại. */
  indexOf(bytes: number): number {
    return indexOfByte(this.content, bytes);
  }
}
