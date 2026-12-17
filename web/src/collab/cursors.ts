import type { ExtensionFactoryInstance } from "@blocknote/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";

/**
 * Con trỏ và vùng chọn của người khác, vẽ bằng decoration của ProseMirror.
 *
 * Decoration chỉ là lớp vẽ: không vào tài liệu, không vào `onChange`, không bao giờ lưu. Toàn bộ
 * giao diện (con trỏ dọc mảnh, nhãn tên, màu) nằm ở **một** khối CSS tên "Con trỏ người khác"
 * trong `styles.css` (lớp `.vn-remote-*` và biến `--vn-cursor-*`); đổi kiểu theo quyết định của
 * T09 chỉ cần sửa khối đó, không đụng tới tệp này.
 */

export interface RemoteCursor {
  userId: number;
  name: string;
  /** Mã khối của trình soạn thảo. */
  blockId: string;
  /** Vị trí trong chữ hiển thị của khối: đầu neo và đầu di động của vùng chọn. */
  anchor: number;
  head: number;
}

/** Số màu trong bảng `--vn-cursor-1..N` của `styles.css`. */
export const CURSOR_COLORS = 8;

/** Màu cố định theo mã người dùng: cùng một người luôn cùng một màu ở mọi máy. */
export function cursorSlot(userId: number): number {
  return (Math.abs(Math.trunc(userId)) % CURSOR_COLORS) + 1;
}

export const remoteCursorsKey = new PluginKey<RemoteCursor[]>("vietnotionRemoteCursors");

interface BlockSpot {
  contentStart: number;
  size: number;
}

function findBlock(doc: import("@tiptap/pm/model").Node, id: string): BlockSpot | null {
  let found: BlockSpot | null = null;
  doc.descendants((node, pos) => {
    if (found) return false;
    if (node.type.name === "blockContainer" && node.attrs.id === id) {
      const content = node.firstChild;
      if (content) found = { contentStart: pos + 2, size: content.content.size };
      return false;
    }
    return true;
  });
  return found;
}

/** Vị trí ProseMirror của một chỗ trong chữ hiển thị của khối `id`, hoặc `null` nếu không còn khối. */
export function positionIn(doc: import("@tiptap/pm/model").Node, id: string, offset: number): number | null {
  const spot = findBlock(doc, id);
  return spot ? spot.contentStart + Math.max(0, Math.min(offset, spot.size)) : null;
}

function caret(cursor: RemoteCursor): HTMLElement {
  const root = document.createElement("span");
  root.className = "vn-remote-cursor";
  root.dataset.slot = String(cursorSlot(cursor.userId));
  root.dataset.user = String(cursor.userId);
  root.contentEditable = "false";
  const label = document.createElement("span");
  label.className = "vn-remote-label";
  label.textContent = cursor.name;
  root.appendChild(label);
  return root;
}

function decorate(doc: import("@tiptap/pm/model").Node, cursors: RemoteCursor[]): DecorationSet {
  const decorations: Decoration[] = [];
  for (const cursor of cursors) {
    const head = positionIn(doc, cursor.blockId, cursor.head);
    if (head === null) continue;
    const anchor = positionIn(doc, cursor.blockId, cursor.anchor) ?? head;
    if (anchor !== head) {
      decorations.push(
        Decoration.inline(Math.min(anchor, head), Math.max(anchor, head), {
          class: "vn-remote-selection",
          "data-slot": String(cursorSlot(cursor.userId)),
        }),
      );
    }
    decorations.push(
      Decoration.widget(head, () => caret(cursor), {
        side: 1,
        key: `remote-cursor-${cursor.userId}-${cursor.name}`,
        ignoreSelection: true,
        stopEvent: () => true,
      }),
    );
  }
  return DecorationSet.create(doc, decorations);
}

/** Khối ProseMirror cho `extensions` của khung soạn thảo. */
export const RemoteCursors: ExtensionFactoryInstance = () => ({
  key: "remoteCursors",
  prosemirrorPlugins: [
    new Plugin<RemoteCursor[]>({
      key: remoteCursorsKey,
      state: {
        init: () => [],
        apply: (transaction, value) => transaction.getMeta(remoteCursorsKey) ?? value,
      },
      props: {
        decorations(state) {
          const cursors = remoteCursorsKey.getState(state) ?? [];
          return cursors.length ? decorate(state.doc, cursors) : DecorationSet.empty;
        },
      },
    }),
  ],
});
