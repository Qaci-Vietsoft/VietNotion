import { Editor } from "@tiptap/core";
import type { EditorView } from "@tiptap/pm/view";

import { buildExtensions } from "../editor/extensions";
import { resetImeState } from "../editor/ime";
import { SlashMenuController } from "../editor/slashMenu";

export interface Harness {
  editor: Editor;
  view: EditorView;
  controller: SlashMenuController;
  wrapper: HTMLElement;
  destroy: () => void;
}

/** Một trình soạn thảo thật (TipTap + ProseMirror) gắn vào DOM của jsdom. */
export function mountEditor(content?: string): Harness {
  const wrapper = document.createElement("div");
  document.body.appendChild(wrapper);
  const element = document.createElement("div");
  wrapper.appendChild(element);

  const controller = new SlashMenuController();
  const editor = new Editor({
    element,
    extensions: buildExtensions(controller),
    content: content ?? "<p></p>",
  });

  return {
    editor,
    view: editor.view,
    controller,
    wrapper,
    destroy: () => {
      resetImeState(editor.view);
      editor.destroy();
      wrapper.remove();
    },
  };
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

/** Text node đang giữ nội dung của khối ngoài cùng thứ `index`. */
function textHostOf(view: EditorView, index: number): HTMLElement {
  const block = view.dom.children[index] as HTMLElement;
  if (!block) throw new Error(`Không có khối ngoài cùng thứ ${index}`);
  return block;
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

/** Nội dung chữ của từng khối ngoài cùng. */
export function blockTexts(view: EditorView): string[] {
  const texts: string[] = [];
  view.state.doc.forEach((node) => texts.push(node.textContent));
  return texts;
}

/** Tên kiểu của từng khối ngoài cùng. */
export function blockTypes(view: EditorView): string[] {
  const types: string[] = [];
  view.state.doc.forEach((node) => types.push(node.type.name));
  return types;
}
