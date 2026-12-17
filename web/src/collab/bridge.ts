import { TextSelection } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";

import { blocksToDoc, docToBlocks, type EditorBlock, type ServerBlock } from "../editor/serialize";
import { isComposing } from "../editor/ime";
import type { VietNotionEditor } from "../editor/schema";
import { flatten, identityOf, orderSaved, sameProps, type IdMap } from "../pageSync";
import { positionIn, remoteCursorsKey, type RemoteCursor } from "./cursors";
import type { CollabSession, RosterEntry } from "./session";
import {
  bodyText,
  diffSplice,
  INLINE_TYPES,
  linePrefix,
  mapIndex,
  markdownToPlain,
  merge3,
  plainOf,
  plainToMarkdown,
  serverOrder,
} from "./text";

/**
 * Cầu nối giữa khung soạn thảo BlockNote và tài liệu CRDT.
 *
 * Tài liệu CRDT chỉ biết **chữ**: mỗi khối một dòng (`page_blocks.content`, đúng chữ máy chủ dựng).
 * Cấu trúc (thêm/xoá/chuyển khối, đổi kiểu, thuộc tính) vẫn đi đường lưu cũ (`savePage`, từng khối
 * một). Vì vậy mỗi lần cần đối chiếu, ta hỏi trước: *khung soạn thảo và bản đã lưu có cùng cấu trúc
 * không?* ([`align`]).
 *
 * - Cùng cấu trúc, khác chữ ("chỉ sửa chữ"): chữ đi thẳng qua CRDT — gõ là hiện ngay ở người khác;
 *   chữ người khác gửi tới được đặt vào đúng khối tại chỗ, không dựng lại cả trang, không làm nhảy
 *   con trỏ của mình.
 * - Khác cấu trúc: không đụng tới CRDT. Đường lưu cũ lo phần cấu trúc, máy chủ phát lại chữ mới
 *   qua CRDT, và ta kéo bản mới về khi rảnh tay (`pull`).
 *
 * Gộp: ba bên (`saved` là chữ đã chắc chắn khớp CRDT, `mine` là khung soạn thảo, `theirs` là CRDT).
 */

/** Khối của khung soạn thảo đã có khối máy chủ tương ứng (cùng định danh, cùng kiểu, cùng thuộc tính). */
export interface Matched {
  server: ServerBlock;
  /** Mã khối của trình soạn thảo. */
  editorId: string;
  /** Chữ khối đó ở khung soạn thảo (Markdown một dòng, đúng dạng `page_blocks.content`). */
  content: string;
}

/** Cách ghép khung soạn thảo với các khối đã lưu. */
export interface Pairing {
  /** Khối máy chủ theo thứ tự máy chủ dựng chữ cả trang. */
  order: ServerBlock[];
  /** Khối nào ghép được, theo mã khối máy chủ. */
  matched: Map<number, Matched>;
  /** Chữ từng khối (theo `order`): của khung soạn thảo nếu ghép được, không thì của bản đã lưu. */
  contents: string[];
}

/**
 * Ghép từng khối của khung soạn thảo với khối đã lưu. Khối chưa lưu (mới gõ), khối đã đổi kiểu hay
 * thuộc tính, khối bảng… không ghép được: chữ của chúng đi đường lưu cũ (`savePage`), không qua
 * CRDT. Nhờ vậy một thao tác cấu trúc đang chờ lưu không chặn chữ ở những khối còn lại.
 */
export function pair(document: EditorBlock[], saved: ServerBlock[], known: IdMap): Pairing {
  const byId = new Map(saved.map((block) => [block.id, block]));
  const matched = new Map<number, Matched>();
  for (const { draft } of flatten(docToBlocks(document), null, [])) {
    const id = identityOf(draft, known);
    const server = id === undefined ? undefined : byId.get(id);
    if (!server || matched.has(server.id) || draft.local_id === undefined) continue;
    if (draft.type !== server.type || !sameProps(draft.props, server.props)) continue;
    matched.set(server.id, { server, editorId: draft.local_id, content: draft.content });
  }
  const order = serverOrder(saved);
  return { order, matched, contents: order.map((block) => matched.get(block.id)?.content ?? block.content) };
}

/**
 * Khung soạn thảo và bản đã lưu có cùng cấu trúc không: cùng số khối, từng khối cùng định danh,
 * kiểu, thuộc tính, khối cha và thứ tự. Khi cùng, một lần lưu chỉ có thể là sửa chữ — mà chữ đã đi
 * qua CRDT — nên không cần gọi đường lưu cũ.
 */
export function sameStructure(document: EditorBlock[], saved: ServerBlock[], known: IdMap): boolean {
  const ordered = orderSaved(saved);
  if (ordered.length !== saved.length) return false;
  const items = flatten(docToBlocks(document), null, []);
  if (items.length !== ordered.length) return false;
  return items.every(({ draft, parent }, i) => {
    const server = ordered[i];
    const parentId = parent === null ? null : ordered[parent].id;
    return (
      identityOf(draft, known) === server.id &&
      draft.type === server.type &&
      sameProps(draft.props, server.props) &&
      parentId === (server.parent_block_id ?? null)
    );
  });
}

function projection(pairing: Pairing): string {
  return pairing.contents.join("\n");
}

/** Chia chữ cả trang về từng khối theo số dòng của `shape`; `null` nếu số dòng không khớp. */
function split(shape: string[], text: string): string[] | null {
  const lines = text.split("\n");
  const result: string[] = [];
  let cursor = 0;
  for (const content of shape) {
    const count = content.split("\n").length;
    result.push(lines.slice(cursor, cursor + count).join("\n"));
    cursor += count;
  }
  return cursor === lines.length ? result : null;
}

const PLAIN_TYPES = new Set(["code", "math", "diagram"]);

interface Caret {
  blockId: string;
  anchor: number;
  head: number;
}

/** Con trỏ hiện tại nếu nằm trọn trong chữ của một khối. */
function caretOf(view: EditorView): Caret | null {
  const { $anchor, $head } = view.state.selection;
  if (!$head.parent.isTextblock || $anchor.parent !== $head.parent || $head.depth < 2) return null;
  const container = $head.node($head.depth - 1);
  if (container.type.name !== "blockContainer") return null;
  return { blockId: String(container.attrs.id), anchor: $anchor.parentOffset, head: $head.parentOffset };
}

export interface BridgeDeps {
  editor: VietNotionEditor;
  session: CollabSession;
  saved: { current: ServerBlock[] };
  known: { current: IdMap };
  applying: { current: boolean };
  /** Đã nạp xong trang (khối đã lưu khớp với khung soạn thảo). */
  ready: () => boolean;
  /** Kéo bản mới về bằng đường REST khi không đặt được tại chỗ. */
  pull: () => void;
}

/** Thời gian tối đa đợi tài liệu CRDT bắt kịp một lần lưu cấu trúc (xem `expect`). */
const CATCH_UP_MS = 3000;

export class EditorBridge {
  private expecting: { text: string; until: number } | null = null;

  constructor(private readonly deps: BridgeDeps) {}

  private view(): EditorView | undefined {
    return this.deps.editor.prosemirrorView;
  }

  private pairing(): Pairing {
    return pair(this.deps.editor.document as unknown as EditorBlock[], this.deps.saved.current, this.deps.known.current);
  }

  /** Cấu trúc khung soạn thảo đang khớp bản đã lưu (xem `sameStructure`). */
  inSync(): boolean {
    return sameStructure(this.deps.editor.document as unknown as EditorBlock[], this.deps.saved.current, this.deps.known.current);
  }

  /**
   * Sau khi lưu cấu trúc bằng đường cũ, máy chủ sẽ phát lại chữ mới qua CRDT. Trong lúc chữ đó chưa
   * tới, tài liệu CRDT còn ở bản cũ: đối chiếu lúc này sẽ tưởng người khác vừa sửa ngược lại. Nên
   * đợi tới khi tài liệu đúng bằng `text` (tối đa vài giây) rồi mới đối chiếu tiếp.
   */
  expect(text: string): void {
    this.expecting = this.deps.session.content === text ? null : { text, until: Date.now() + CATCH_UP_MS };
  }

  /**
   * Đối chiếu khung soạn thảo với tài liệu CRDT và làm cho hai bên cùng chữ. Gọi sau mỗi lần sửa,
   * sau mỗi thay đổi từ xa và khi hết ghép chữ. Chạy đồng bộ, nên giữa hai lần gọi hai bên không
   * lệch quá một thao tác.
   */
  reconcile(): void {
    const { session, saved, applying } = this.deps;
    if (!this.deps.ready() || applying.current) return;
    const view = this.view();
    // Đang ghép chữ: không động vào khối đang soạn; hết ghép sẽ gọi lại.
    if (view && isComposing(view)) return;
    if (this.expecting) {
      if (session.content !== this.expecting.text && Date.now() < this.expecting.until) return;
      this.expecting = null;
    }

    const theirs = session.content;
    const base = bodyText(saved.current);
    const pairing = this.pairing();
    const mine = projection(pairing);
    let target = theirs;
    if (mine !== base) target = session.canSend ? merge3(base, mine, theirs) : theirs;
    if (target === theirs && target === mine && mine === base) return;

    const lines = split(pairing.contents, target);
    if (!lines) {
      // Số dòng đổi (người khác thêm/xoá khối): đường kéo-về lo, vì cần dựng lại cấu trúc.
      this.deps.pull();
      return;
    }
    if (target !== theirs) session.setContent(target, diffSplice(theirs, target));
    if (target !== mine && !this.place(pairing, lines)) {
      this.deps.pull();
      return;
    }
    const byId = new Map(pairing.order.map((block, index) => [block.id, lines[index]]));
    saved.current = saved.current.map((block) => ({ ...block, content: byId.get(block.id) ?? block.content }));
  }

  /** Đặt chữ mới của người khác vào đúng khối của khung soạn thảo, giữ con trỏ của mình. */
  private place(pairing: Pairing, next: string[]): boolean {
    const { editor, applying } = this.deps;
    const changed: Array<{ index: number; matched: Matched }> = [];
    for (let index = 0; index < pairing.order.length; index += 1) {
      if (next[index] === pairing.contents[index]) continue;
      const matched = pairing.matched.get(pairing.order[index].id);
      // Khối chưa ghép được thì khung soạn thảo không có chữ của nó để sửa: chỉ cập nhật bản đã lưu.
      if (!matched) continue;
      const { type, props } = pairing.order[index];
      if (INLINE_TYPES.has(type)) {
        if (next[index].includes("\n") || !next[index].startsWith(linePrefix(type, props))) return false;
      } else if (!PLAIN_TYPES.has(type)) {
        return false;
      }
      changed.push({ index, matched });
    }
    if (!changed.length) return true;

    const view = this.view();
    const caret = view?.hasFocus() ? caretOf(view) : null;
    const display = (index: number, text: string) =>
      INLINE_TYPES.has(pairing.order[index].type)
        ? plainOf(text.slice(linePrefix(pairing.order[index].type, pairing.order[index].props).length))
        : text;

    applying.current = true;
    try {
      editor.transact((transaction) => {
        // Chữ người khác gõ không được vào lịch sử hoàn tác của mình: Ctrl+Z chỉ hoàn tác của mình.
        transaction.setMeta("addToHistory", false);
        for (const { index, matched } of changed) {
          const [converted] = blocksToDoc([{ ...pairing.order[index], content: next[index], parent_block_id: null }]);
          (editor as unknown as { updateBlock: (id: string, update: unknown) => void }).updateBlock(matched.editorId, {
            content: converted.content,
          });
        }
      });
      const edited = caret ? changed.find(({ matched }) => matched.editorId === caret.blockId) : undefined;
      if (view && caret && edited) {
        const spliced = diffSplice(
          display(edited.index, pairing.contents[edited.index]),
          display(edited.index, next[edited.index]),
        );
        const map = (offset: number) => (spliced ? mapIndex(offset, spliced) : offset);
        const anchor = positionIn(view.state.doc, caret.blockId, map(caret.anchor));
        const head = positionIn(view.state.doc, caret.blockId, map(caret.head));
        if (anchor !== null && head !== null) {
          view.dispatch(
            view.state.tr.setSelection(TextSelection.create(view.state.doc, anchor, head)).setMeta("addToHistory", false),
          );
        }
      }
    } finally {
      applying.current = false;
    }
    return true;
  }

  /** Vị trí (UTF-16) đầu chữ của khối thứ `index` (theo thứ tự máy chủ) trong chữ cả trang. */
  private startOf(pairing: Pairing, index: number): number {
    let start = 0;
    for (let i = 0; i < index; i += 1) start += pairing.contents[i].length + 1;
    return start;
  }

  /** Báo con trỏ/vùng chọn của mình cho người khác. */
  sendCursor(): void {
    const { session } = this.deps;
    const view = this.view();
    if (!view || !session.live || !this.deps.ready()) return;
    const caret = caretOf(view);
    if (!caret) return;
    const pairing = this.pairing();
    if (projection(pairing) !== session.content) return;
    const index = pairing.order.findIndex((block) => pairing.matched.get(block.id)?.editorId === caret.blockId);
    if (index < 0) return;
    const start = this.startOf(pairing, index);
    const { type, props } = pairing.order[index];
    const toColumn = (plain: number) => {
      if (!INLINE_TYPES.has(type)) return plain;
      const prefix = linePrefix(type, props).length;
      return prefix + plainToMarkdown(pairing.contents[index].slice(prefix), plain);
    };
    session.cursor(start + toColumn(caret.anchor), start + toColumn(caret.head));
  }

  /** Vẽ con trỏ của những người khác từ danh sách đã quy về vị trí chữ hiện tại. */
  showRoster(positions: Array<{ entry: RosterEntry; anchor: number; head: number }>): void {
    const { session } = this.deps;
    const view = this.view();
    if (!view) return;
    const cursors: RemoteCursor[] = [];
    const pairing = this.deps.ready() ? this.pairing() : null;
    if (pairing && projection(pairing) === session.content) {
      const locate = (at: number) => {
        let start = 0;
        for (let index = 0; index < pairing.contents.length; index += 1) {
          const end = start + pairing.contents[index].length;
          if (at <= end) return { index, column: at - start };
          start = end + 1;
        }
        return null;
      };
      for (const { entry, anchor, head } of positions) {
        if (entry.user_id === session.me) continue;
        const at = locate(head);
        if (!at) continue;
        const matched = pairing.matched.get(pairing.order[at.index].id);
        if (!matched) continue;
        const { type, props } = pairing.order[at.index];
        const toPlain = (column: number) => {
          if (!INLINE_TYPES.has(type)) return column;
          const prefix = linePrefix(type, props).length;
          return markdownToPlain(pairing.contents[at.index].slice(prefix), Math.max(0, column - prefix));
        };
        const from = locate(anchor);
        cursors.push({
          userId: entry.user_id,
          name: entry.name.replace(/^dev:/, ""),
          blockId: matched.editorId,
          anchor: toPlain(from && from.index === at.index ? from.column : at.column),
          head: toPlain(at.column),
        });
      }
    }
    view.dispatch(view.state.tr.setMeta(remoteCursorsKey, cursors).setMeta("addToHistory", false));
  }
}
