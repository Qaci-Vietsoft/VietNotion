import { vi } from "@blocknote/core/locales";

import { RemoteCursors } from "../collab/cursors";
import { isComposing, VietnameseIme } from "./ime";
import { looksLikeMarkdown, splitMathFences } from "./markdown";
import { schema, type VietNotionEditor, type VietNotionPartialBlock } from "./schema";

/**
 * Tùy chọn dựng khung soạn thảo, dùng chung cho ứng dụng và cho bài kiểm.
 *
 * Một chỗ duy nhất, vì bài học đắt nhất của phần này là: bài kiểm dựng khung soạn thảo khác với
 * ứng dụng thì xanh mà ứng dụng vẫn vỡ. Lá chắn bộ gõ từng gắn sai phần tử, qua hết bài kiểm
 * dựng tay rồi vỡ Telex trong ứng dụng thật. Bài kiểm phải dựng đúng thứ ứng dụng dựng.
 */

/** Tải một tệp lên kho tệp của trang, trả về tham chiếu `/api/attachments/<id>`. */
export type UploadFile = (file: File) => Promise<string>;

export interface EditorSetup {
  /** Nội dung mở đầu; thiếu thì một đoạn văn rỗng. */
  initialContent?: VietNotionPartialBlock[];
  /** Có thì khối ảnh mở được hộp chọn tệp; không có thì BlockNote ẩn phần tải lên. */
  upload?: UploadFile;
}

/**
 * Dán văn bản thường vào khung soạn thảo.
 *
 * Hai trường hợp, đúng hai nhánh, đúng như đặc tả đòi:
 *
 * - có dấu hiệu Markdown (hoặc nhiều dòng) → đọc thành các khối, giữ nguyên thứ tự;
 * - một dòng chữ thường → chèn thẳng vào khối đang có con trỏ, **không** tạo khối mới.
 *
 * Việc đọc Markdown do `editor.tryParseMarkdownToBlocks` của BlockNote lo; ở đây chỉ còn quyết
 * định đi nhánh nào, vì heuristic của BlockNote khác heuristic đặc tả nêu.
 */
function pasteVietNotion(editor: VietNotionEditor, event: ClipboardEvent): boolean | undefined {
  const data = event.clipboardData;
  if (!data) return undefined;
  // Có HTML thì để BlockNote lo: HTML đã mang đủ cấu trúc.
  if (data.types.includes("text/html") || data.types.includes("blocknote/html")) {
    return undefined;
  }
  const text = data.getData("text/plain");
  if (!text) return undefined;

  if (!looksLikeMarkdown(text)) {
    editor.pasteText(text);
    return true;
  }

  // Khối công thức `$$…$$` được lấy ra trước: remark của BlockNote không biết kiểu khối này.
  const blocks = splitMathFences(text).flatMap((part) =>
    part.kind === "math"
      ? ([{ type: "math", content: part.text }] as VietNotionPartialBlock[])
      : (editor.tryParseMarkdownToBlocks(part.text) as VietNotionPartialBlock[]),
  );
  if (blocks.length === 0) return true;
  editor.replaceBlocks([editor.getTextCursorPosition().block], blocks);
  return true;
}

/**
 * Tùy chọn cho `useCreateBlockNote` (ứng dụng) và `BlockNoteEditor.create` (bài kiểm).
 *
 * Trả về một đối tượng thường, không phải hook, nên cả hai đường dựng đều dùng được.
 */
export function editorOptions(setup: EditorSetup = {}) {
  return {
    schema,
    // Từ điển tiếng Việt sẵn có của BlockNote lo chữ trong thanh định dạng, menu lề và các hộp
    // thoại; nhãn danh sách lệnh thì `slashCommands.tsx` tự liệt kê.
    dictionary: {
      ...vi,
      // Lời gợi ý trong dòng trống, viết cho học sinh: nói việc làm được, không nói "định dạng".
      placeholders: {
        ...vi.placeholders,
        default: "Gõ để ghi bài, hoặc gõ / để chèn danh sách, bảng, hình ảnh…",
        toggleListItem: "Mục gấp mở",
        checkListItem: "Việc cần làm",
      },
    },
    // Lá chắn bộ gõ tiếng Việt — ràng buộc xuyên suốt của dự án. Xem `ime.ts`.
    extensions: [VietnameseIme, RemoteCursors],
    initialContent: setup.initialContent ?? [{ type: "paragraph" as const }],
    uploadFile: setup.upload,
    pasteHandler: ({
      event,
      editor,
      defaultPasteHandler,
    }: {
      event: ClipboardEvent;
      editor: VietNotionEditor;
      defaultPasteHandler: () => boolean | undefined;
    }) => {
      // Trong lúc bộ gõ đang ghép chữ thì không dán gì: để bộ gõ chốt chữ xong đã.
      if (editor.prosemirrorView && isComposing(editor.prosemirrorView)) return true;
      const handled = pasteVietNotion(editor, event);
      return handled === undefined ? defaultPasteHandler() : handled;
    },
  };
}

export type { VietNotionEditor, VietNotionPartialBlock };
