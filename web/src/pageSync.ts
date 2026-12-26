import { api } from "./api";
import type { DraftBlock, ServerBlock } from "./editor/serialize";

/**
 * Ghi tài liệu đang soạn về chuỗi khối của máy chủ.
 *
 * Mục tiêu là **giữ định danh khối** khi người dùng chỉ sửa chữ: khối ở cùng vị trí và cùng
 * khối cha được sửa tại chỗ (`PATCH`), chỉ khối mới mới được tạo và chỉ khối đã mất mới bị bỏ.
 * Nhờ vậy liên kết tới khối, bình luận và lịch sử không bị đứt sau mỗi lần lưu.
 */

export interface Flat {
  draft: DraftBlock;
  /** Chỉ số khối cha trong chính mảng này, `null` nếu là khối ngoài cùng. */
  parent: number | null;
}

export function flatten(drafts: DraftBlock[], parent: number | null, out: Flat[]): Flat[] {
  for (const draft of drafts) {
    const index = out.length;
    out.push({ draft, parent });
    if (draft.children?.length) flatten(draft.children, index, out);
  }
  return out;
}

const byPosition = (a: ServerBlock, b: ServerBlock) =>
  a.position - b.position || a.id - b.id;

/** Khối đã lưu, xếp theo đúng thứ tự tài liệu: khối con nằm ngay sau khối cha. */
export function orderSaved(blocks: ServerBlock[]): ServerBlock[] {
  const ordered: ServerBlock[] = [];
  for (const top of blocks.filter((b) => b.parent_block_id === null).sort(byPosition)) {
    ordered.push(top);
    ordered.push(...blocks.filter((b) => b.parent_block_id === top.id).sort(byPosition));
  }
  return ordered;
}

export function sameProps(left: unknown, right: unknown): boolean {
  return JSON.stringify(left ?? {}) === JSON.stringify(right ?? {});
}

/**
 * Id BlockNote → id máy chủ của các khối đã lưu trong phiên này, theo từng trang.
 *
 * Khối nạp từ máy chủ mang sẵn id máy chủ (chuỗi số). Khối vừa gõ mang id ngẫu nhiên của BlockNote;
 * sau lần lưu đầu nó có id máy chủ, và bảng này nhớ điều đó để lần lưu sau sửa đúng khối ấy thay
 * vì xoá đi tạo lại.
 */
export type IdMap = Map<string, number>;

/** Khối máy chủ mà một khối nháp vốn là, nếu có. */
export function identityOf(draft: DraftBlock, known: IdMap): number | undefined {
  if (!draft.local_id) return undefined;
  if (/^\d+$/.test(draft.local_id)) return Number(draft.local_id);
  return known.get(draft.local_id);
}

/**
 * Lưu theo **danh tính**, không theo vị trí.
 *
 * Bản cũ ghép khối nháp thứ i với khối đã lưu thứ i: chèn một đoạn lên đầu trang thì mọi khối phía
 * dưới bị ghi đè nội dung sang id khác — nhận xét neo theo khối nhảy sang chỗ khác, lịch sử ghi
 * "sửa" thay vì "chèn". Giờ mỗi khối nháp tìm đúng khối máy chủ của nó; khối đứng sai chỗ thì được
 * chuyển (`move`), khối mới được tạo đúng chỗ, khối không còn ai nhận thì bị xoá.
 *
 * Hàng của bảng là ngoại lệ: một bảng BlockNote là nhiều khối máy chủ, chỉ hàng đầu mang id; các
 * hàng sau nhận khối `table` đứng ngay sau hàng vừa dùng.
 */
export async function savePage(
  page: number,
  saved: ServerBlock[],
  drafts: DraftBlock[],
  known: IdMap = new Map(),
): Promise<ServerBlock[]> {
  const flat = flatten(drafts, null, []);
  const ordered = orderSaved(saved);
  const byId = new Map(saved.map((block) => [block.id, block]));
  // Id đã có khối nháp nhận làm của mình: không đem dùng cho khối khác.
  const claimed = new Set<number>();
  for (const { draft } of flat) {
    const id = identityOf(draft, known);
    if (id !== undefined && byId.has(id)) claimed.add(id);
  }

  // Thứ tự hiện có ở máy chủ theo từng khối cha, cập nhật dần khi tạo hay chuyển khối.
  const order = new Map<number | null, number[]>();
  const listOf = (parent: number | null) => {
    if (!order.has(parent)) order.set(parent, []);
    return order.get(parent)!;
  };
  for (const block of ordered) listOf(block.parent_block_id ?? null).push(block.id);
  const place = (id: number, parent: number | null, after: number | null) => {
    for (const list of order.values()) {
      const at = list.indexOf(id);
      if (at >= 0) list.splice(at, 1);
    }
    const list = listOf(parent);
    list.splice(after === null ? 0 : list.indexOf(after) + 1, 0, id);
  };

  const ids: number[] = [];
  const keep = new Set<number>();
  const mine = new Map<number, DraftBlock>();
  const lastAt = new Map<number | null, number | null>();
  let previous: { id: number; type: string } | null = null;

  for (const { draft, parent } of flat) {
    const parentId = parent === null ? null : ids[parent];
    const after = lastAt.get(parentId) ?? null;
    const identity = identityOf(draft, known);

    let candidate: ServerBlock | undefined;
    if (identity !== undefined && byId.has(identity) && !keep.has(identity)) {
      candidate = byId.get(identity);
    } else if (identity === undefined && draft.type === "table" && previous?.type === "table") {
      const next = ordered[ordered.findIndex((block) => block.id === previous!.id) + 1];
      if (next && next.type === "table" && !keep.has(next.id) && !claimed.has(next.id)) candidate = next;
    }

    let id: number;
    if (candidate) {
      id = candidate.id;
      // Khối đứng trước trong thứ tự hiện có, bỏ qua các khối sắp bị xoá (không ai nhận, chưa
      // dùng): xoá khối đầu không được kéo theo một lệnh chuyển thừa cho khối thứ hai.
      const list = listOf(candidate.parent_block_id ?? null);
      let before: number | null = null;
      for (let at = list.indexOf(id) - 1; at >= 0; at -= 1) {
        if (claimed.has(list[at]) || keep.has(list[at])) {
          before = list[at];
          break;
        }
      }
      try {
        if ((candidate.parent_block_id ?? null) !== parentId || before !== after) {
          await api.moveBlock(page, id, { parent_block_id: parentId, after, first: after === null });
          place(id, parentId, after);
        }
        const unchanged =
          candidate.type === draft.type &&
          candidate.content === draft.content &&
          sameProps(candidate.props, draft.props);
        if (!unchanged) {
          await api.updateBlock(page, id, { type: draft.type, content: draft.content, props: draft.props });
        }
      } catch (reason) {
        // Người khác vừa xoá khối này mà mình lại đang sửa nó: giữ chữ của mình bằng một khối mới.
        if (!gone(reason)) throw reason;
        id = await create(page, draft, parentId, after);
        place(id, parentId, after);
      }
    } else {
      id = await create(page, draft, parentId, after);
      place(id, parentId, after);
    }
    if (draft.local_id) known.set(draft.local_id, id);
    mine.set(id, draft);
    ids.push(id);
    keep.add(id);
    lastAt.set(parentId, id);
    previous = { id, type: draft.type };
  }

  for (const block of ordered) {
    if (keep.has(block.id)) continue;
    // Người khác đã xoá trước thì thôi: điều mình muốn (khối không còn) đã đúng.
    await api.deleteBlock(page, block.id).catch((reason: unknown) => {
      if (!gone(reason)) throw reason;
    });
  }

  // Mốc cho lần lưu sau là **những gì người này đang thấy**, không phải toàn bộ máy chủ. Lấy cả
  // trang máy chủ làm mốc thì khối người khác vừa thêm (chưa hiện trên màn hình này) sẽ bị lần lưu
  // sau xoá mất, và chữ người khác vừa sửa bị đổi ngược về bản cũ. Thay đổi của người khác được
  // kéo về riêng (PageEditor, khi rảnh tay) rồi mới thành mốc.
  const server = await api.blocks(page);
  return server
    .filter((block) => keep.has(block.id))
    .map((block) => {
      const draft = mine.get(block.id);
      return draft ? { ...block, type: draft.type, content: draft.content, props: draft.props } : block;
    });
}

/** Lỗi "không còn khối này" (người khác vừa xoá). */
function gone(reason: unknown): boolean {
  return (reason as { status?: number } | null)?.status === 404;
}

async function create(page: number, draft: DraftBlock, parentId: number | null, after: number | null): Promise<number> {
  const created = await api.createBlock(page, {
    type: draft.type,
    content: draft.content,
    props: draft.props,
    parent_block_id: parentId,
    after,
    first: after === null,
  });
  return created.id;
}

/**
 * Nội dung trên màn hình (`drafts`) có đúng như bản máy chủ không — so kiểu, chữ, thuộc tính theo
 * thứ tự trang. Dùng để biết có cần kéo thay đổi của người khác về hay không.
 */
export function sameAsServer(drafts: DraftBlock[], server: ServerBlock[]): boolean {
  const mineFlat = flatten(drafts, null, []).map(({ draft }) => [draft.type, draft.content, JSON.stringify(draft.props ?? {})]);
  const theirs = orderSaved(server).map((block) => [block.type, block.content, JSON.stringify(block.props ?? {})]);
  return JSON.stringify(mineFlat) === JSON.stringify(theirs);
}

/** Tên mặc định máy chủ đặt cho trang mới. */
export const UNTITLED = "Trang không tên";

/**
 * Tên lấy từ dòng chữ đầu tiên của trang, cho trang người dùng chưa đặt tên (như Ghi chú trên
 * điện thoại): danh sách khỏi toàn "Trang không tên". Dài quá thì cắt ở ranh giới từ.
 * Trang chưa có chữ nào thì trả `null`.
 */
export function titleFromFirstLine(blocks: ReadonlyArray<{ content?: unknown; children?: unknown }>, max = 60): string | null {
  const textOf = (content: unknown): string =>
    Array.isArray(content)
      ? content
          .map((item) => {
            if (!item || typeof item !== "object") return "";
            const inline = item as { type?: string; text?: unknown; content?: unknown };
            if (typeof inline.text === "string") return inline.text;
            return textOf(inline.content);
          })
          .join("")
      : "";
  const walk = (list: ReadonlyArray<{ content?: unknown; children?: unknown }>): string | null => {
    for (const block of list) {
      const line = textOf(block.content).replace(/\s+/g, " ").trim();
      if (line) return line;
      if (Array.isArray(block.children)) {
        const inner = walk(block.children as Array<{ content?: unknown; children?: unknown }>);
        if (inner) return inner;
      }
    }
    return null;
  };
  const line = walk(blocks);
  if (!line) return null;
  if (line.length <= max) return line;
  const cut = line.slice(0, max);
  const space = cut.lastIndexOf(" ");
  return `${(space > max / 2 ? cut.slice(0, space) : cut).trimEnd()}…`;
}

/**
 * Hàng đợi lưu: mỗi lúc chỉ **một** lần lưu chạy.
 *
 * Hai lần lưu chồng nhau cùng đọc một mốc `saved` cũ và một bảng id chưa biết khối vừa tạo, nên cả
 * hai cùng tạo khối mới — chữ và hàng bảng bị nhân đôi trên máy chủ (VN_04). Mạng chậm là đủ để gặp:
 * đang sửa chung thì 250 ms đã hẹn lưu, mà một lần lưu có thêm khối gồm vài yêu cầu nối tiếp nhau.
 *
 * Xin lưu trong lúc đang lưu thì không chạy song song mà chạy lại **đúng một lần** nữa khi lần đang
 * chạy xong, bằng việc lưu mới nhất được xin (nó đọc khung soạn thảo lúc chạy, nên gồm mọi chữ gõ
 * thêm). Hết việc thì gọi `onIdle`.
 */
export class SaveQueue {
  private running = false;
  private next: (() => Promise<void>) | null = null;

  constructor(private readonly onIdle: () => void = () => undefined) {}

  /** Đang có lần lưu chạy. */
  get busy(): boolean {
    return this.running;
  }

  async run(task: () => Promise<void>): Promise<void> {
    if (this.running) {
      this.next = task;
      return;
    }
    this.running = true;
    try {
      await task();
    } finally {
      this.running = false;
      const next = this.next;
      this.next = null;
      if (next) void this.run(next);
      else this.onIdle();
    }
  }
}
