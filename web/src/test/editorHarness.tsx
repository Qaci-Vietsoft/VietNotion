import { SuggestionMenu } from "@blocknote/core/extensions";
import { useCreateBlockNote } from "@blocknote/react";
import { act, render, waitFor } from "@testing-library/react";
import type { EditorView } from "@tiptap/pm/view";

import { EditorSurface } from "../components/EditorSurface";
import { editorOptions } from "../editor/createEditor";
import { resetImeState } from "../editor/ime";
import type { VietNotionEditor, VietNotionPartialBlock } from "../editor/schema";

/**
 * Dựng khung soạn thảo **đúng như ứng dụng**: qua React, qua `EditorSurface`, tức là qua
 * `BlockNoteView` thật và danh sách lệnh thật.
 *
 * Đây không phải chuyện sạch sẽ mà là chuyện đúng/sai: lá chắn bộ gõ từng gắn vào phần tử cha
 * của `view.dom`, qua hết bài kiểm dựng tay rồi vỡ Telex trong ứng dụng, vì React dời `view.dom`
 * sau khi plugin đã dựng. Bài kiểm dựng tay không thấy được lỗi đó.
 */

export interface Harness {
  editor: VietNotionEditor;
  view: EditorView;
  /** Phần tử bọc ngoài, nơi tìm tay nắm kéo và danh sách lệnh. */
  container: HTMLElement;
  destroy: () => void;
}

export async function mountEditor(initialContent?: VietNotionPartialBlock[]): Promise<Harness> {
  let editor: VietNotionEditor | null = null;

  function Host() {
    const options = editorOptions({ initialContent });
    const instance = useCreateBlockNote(options);
    editor = instance;
    return <EditorSurface editor={instance} className="vn-editor" />;
  }

  const rendered = render(<Host />);
  await waitFor(() => expect(editor).not.toBeNull());
  await waitFor(() => expect(editor!.prosemirrorView).toBeTruthy());

  return {
    editor: editor!,
    view: editor!.prosemirrorView as EditorView,
    container: rendered.container,
    destroy: () => {
      resetImeState(editor!.prosemirrorView as EditorView);
      rendered.unmount();
    },
  };
}

/**
 * Chờ cho mọi thứ lắng xuống.
 *
 * Hai nhịp, không phải một: danh sách lệnh lấy mục qua `await` (nhịp thứ nhất), rồi kho trạng
 * thái của BlockNote báo cho React dựng lại (nhịp thứ hai). Chỉ chờ một nhịp thì phần tử của
 * danh sách còn nằm lại trong DOM dù BlockNote đã đóng danh sách.
 */
export async function settle(): Promise<void> {
  for (let round = 0; round < 2; round += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
  }
}

/** Gõ từng ký tự như người dùng, qua đúng đường `handleTextInput` của ProseMirror. */
export function typePlain(view: EditorView, text: string): void {
  for (const char of text) {
    const { from, to } = view.state.selection;
    const deflt = () => view.state.tr.insertText(char, from, to);
    const handled = view.someProp("handleTextInput", (handler) =>
      handler(view, from, to, char, deflt),
    );
    if (!handled) view.dispatch(deflt());
  }
}

/** Một sự kiện bàn phím thật, đi qua đúng bộ xử lý `keydown` của ProseMirror. */
export function pressKey(view: EditorView, key: string): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
  view.dom.dispatchEvent(event);
  return event;
}

/**
 * Phần tử đang giữ chữ của khối ngoài cùng thứ `index`.
 *
 * Trong BlockNote chữ của khối nằm ở `.bn-inline-content`, sâu ba lớp dưới khối ngoài cùng
 * (`.bn-block-outer > .bn-block > .bn-block-content > .bn-inline-content`). Bộ gõ thật sửa
 * đúng text node ở đó, nên bài kiểm cũng phải sửa đúng chỗ đó.
 */
function textHostOf(view: EditorView, index: number): HTMLElement {
  const hosts = view.dom.querySelectorAll<HTMLElement>(".bn-inline-content");
  const host = hosts[index];
  if (!host) throw new Error(`Không có khối ngoài cùng thứ ${index}`);
  return host;
}

/**
 * Danh sách lệnh có đang mở không, **theo chính BlockNote**.
 *
 * Phải hỏi BlockNote chứ không đếm phần tử trong DOM: hộp nổi của danh sách do `floating-ui`
 * giữ lại trong lúc chạy hiệu ứng đóng, mà jsdom không chạy hiệu ứng nào, nên trong bài kiểm
 * phần tử ấy nằm lại mãi dù BlockNote đã đóng danh sách. Trạng thái của BlockNote mới là thứ
 * quyết định danh sách có nhận phím nữa hay không.
 *
 * Phần **người dùng thấy** thì kiểm bằng [`menuItems`]: không còn mục nào là không còn danh
 * sách trên màn hình. Việc hộp nổi biến mất hẳn thì phải xem bằng mắt trong trình duyệt thật.
 */
export function menuShown(harness: Harness): boolean {
  return harness.editor.getExtension(SuggestionMenu)?.shown() ?? false;
}

/** Các khối ngoài cùng trong DOM, bỏ qua khối đuôi (chỉ là trang trí, không phải khối thật). */
export function blockElements(view: EditorView): HTMLElement[] {
  return Array.from(
    view.dom.querySelectorAll<HTMLElement>(":scope > .bn-block-group > .bn-block-outer"),
  );
}

/**
 * Diễn lại một lượt ghép chữ của bộ gõ tiếng Việt (Telex hoặc VNI).
 *
 * Diễn **đúng** những gì bộ gõ thật làm, chứ không giả bằng phím thường:
 *
 * 1. `compositionstart`;
 * 2. mỗi phím trong âm tiết: `keydown` rồi bộ gõ **sửa thẳng DOM** và bắn `compositionupdate`;
 * 3. `compositionend` mang âm tiết đã ghép xong;
 * 4. ProseMirror đọc lại DOM (`domObserver.flush`) đúng như trong trình duyệt.
 *
 * Nhờ vậy bài kiểm thấy được chính cái bẫy của đặc tả: `keydown` vẫn bắn trong lúc ghép chữ.
 * Bài kiểm chỉ bắn `keydown` sẽ xanh trong khi Telex thật đang vỡ.
 */
export function composeSyllable(
  view: EditorView,
  options: {
    /** Các phím người dùng bấm, ví dụ ["T","i","e","e","n","g","s"] cho Telex. */
    keys: string[];
    /** Chữ bộ gõ hiện ra sau từng phím; thiếu thì dùng chính phím vừa bấm. */
    previews?: string[];
    /** Âm tiết hoàn chỉnh, đi kèm `compositionend`. */
    result: string;
    /** Chỉ số khối ngoài cùng đang soạn. */
    blockIndex?: number;
    /** Chữ đã có sẵn trước âm tiết này trong khối. */
    prefix?: string;
    /** Hàm chạy ngay sau `compositionstart` (ví dụ: bấm Enter giữa lúc ghép chữ). */
    whileComposing?: () => void;
  },
): void {
  const { keys, result, previews, blockIndex = 0, prefix = "", whileComposing } = options;
  const host = textHostOf(view, blockIndex);

  const paint = (text: string) => {
    host.textContent = prefix + text;
  };

  view.dom.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true, data: "" }));
  whileComposing?.();

  let shown = "";
  keys.forEach((key, position) => {
    view.dom.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
    );
    shown = previews ? previews[position] : shown + key;
    paint(shown);
    view.dom.dispatchEvent(
      new CompositionEvent("compositionupdate", { bubbles: true, data: shown }),
    );
  });

  paint(result);
  view.dom.dispatchEvent(
    new CompositionEvent("compositionend", { bubbles: true, data: result }),
  );
  // Trình duyệt thật gọi bước này sau `compositionend`; ở đây gọi tay cho khỏi phải chờ.
  (view as unknown as { domObserver: { flush: () => void } }).domObserver.flush();
}

/**
 * Chữ thuần của một mảnh nội dung inline.
 *
 * Nhận cả ba hình dạng BlockNote dùng: chuỗi, mảng đoạn chữ, và một ô bảng (`{ content }`).
 */
export function inlineText(content: unknown): string {
  if (typeof content === "string") return content;
  if (Array.isArray(content)) return content.map(inlineText).join("");
  if (typeof content !== "object" || content === null) return "";
  const item = content as { text?: string; content?: unknown };
  return item.text ?? inlineText(item.content);
}

/** Nội dung chữ của từng khối ngoài cùng. */
export function blockTexts(editor: VietNotionEditor): string[] {
  return editor.document.map((block) => inlineText(block.content));
}

/** Tên kiểu của từng khối ngoài cùng, theo tên kiểu của BlockNote. */
export function blockTypes(editor: VietNotionEditor): string[] {
  return editor.document.map((block) => block.type);
}
