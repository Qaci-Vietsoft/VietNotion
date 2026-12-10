import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";

import { isComposing } from "./ime";
import { looksLikeMarkdown, parseMarkdownBlocks } from "./markdown";

/**
 * Dán Markdown thành nhiều khối.
 *
 * Hai trường hợp, đúng hai nhánh:
 *
 * - văn bản dán có dấu hiệu Markdown (hoặc nhiều dòng) → đọc thành các khối và chèn theo đúng
 *   thứ tự trong văn bản;
 * - một dòng chữ thường → chèn thẳng vào khối đang có con trỏ, **không** tạo khối mới.
 *
 * Nếu trong clipboard có HTML thì để ProseMirror lo, vì dữ liệu HTML đã mang đủ cấu trúc.
 */
export const MarkdownPaste = Extension.create({
  name: "markdownPaste",
  addProseMirrorPlugins() {
    const editor = this.editor;
    return [
      new Plugin({
        key: new PluginKey("markdownPaste"),
        props: {
          handlePaste: (view, event) => {
            if (isComposing(view)) return false;
            const data = event.clipboardData;
            if (!data) return false;
            if (data.getData("text/html")) return false;
            const text = data.getData("text/plain");
            if (!text) return false;

            event.preventDefault();
            if (!looksLikeMarkdown(text)) {
              view.dispatch(view.state.tr.insertText(text));
              return true;
            }
            const blocks = parseMarkdownBlocks(text);
            if (blocks.length === 0) return true;
            editor.commands.insertContent(blocks);
            return true;
          },
        },
      }),
    ];
  },
});
