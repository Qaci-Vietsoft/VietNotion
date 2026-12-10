import type { Editor, Range } from "@tiptap/core";

import { matchesQuery } from "./vietnamese";

/** Một lệnh trong danh sách gạch chéo. */
export interface SlashCommand {
  /** Khóa ổn định, dùng cho bài kiểm và thuộc tính `data-command`. */
  id: string;
  /** Nhãn hiện cho người dùng, luôn viết có dấu. */
  label: string;
  /** Từ khóa phụ để khớp thêm (viết tắt, tên tiếng Anh thông dụng). */
  keywords: string[];
  /** Mô tả ngắn hiện bên dưới nhãn. */
  hint: string;
  /** Đổi khối hiện tại sang kiểu của lệnh. `range` là cả đoạn `/truy vấn`. */
  run: (editor: Editor, range: Range) => void;
}

/** Xóa phần `/truy vấn` rồi trả về chuỗi lệnh đang chờ gắn tiếp. */
function at(editor: Editor, range: Range) {
  return editor.chain().focus().deleteRange(range);
}

export const SLASH_COMMANDS: SlashCommand[] = [
  {
    id: "paragraph",
    label: "Văn bản",
    keywords: ["doan", "paragraph", "text"],
    hint: "Đoạn văn thường",
    run: (editor, range) => at(editor, range).setParagraph().run(),
  },
  {
    id: "heading-1",
    label: "Tiêu đề 1",
    keywords: ["h1", "heading", "tieu de"],
    hint: "Tiêu đề cấp một",
    run: (editor, range) => at(editor, range).setNode("heading", { level: 1 }).run(),
  },
  {
    id: "heading-2",
    label: "Tiêu đề 2",
    keywords: ["h2", "heading", "tieu de"],
    hint: "Tiêu đề cấp hai",
    run: (editor, range) => at(editor, range).setNode("heading", { level: 2 }).run(),
  },
  {
    id: "heading-3",
    label: "Tiêu đề 3",
    keywords: ["h3", "heading", "tieu de"],
    hint: "Tiêu đề cấp ba",
    run: (editor, range) => at(editor, range).setNode("heading", { level: 3 }).run(),
  },
  {
    id: "bullet-list",
    label: "Danh sách gạch đầu dòng",
    keywords: ["bullet", "ul", "danh sach"],
    hint: "Danh sách không thứ tự",
    run: (editor, range) => at(editor, range).toggleBulletList().run(),
  },
  {
    id: "ordered-list",
    label: "Danh sách có số",
    keywords: ["ordered", "ol", "so", "danh sach"],
    hint: "Danh sách đánh số",
    run: (editor, range) => at(editor, range).toggleOrderedList().run(),
  },
  {
    id: "task-list",
    label: "Việc cần làm",
    keywords: ["todo", "task", "checkbox", "viec"],
    hint: "Danh sách có ô đánh dấu",
    run: (editor, range) => at(editor, range).toggleTaskList().run(),
  },
  {
    id: "blockquote",
    label: "Trích dẫn",
    keywords: ["quote", "trich"],
    hint: "Khối trích dẫn",
    run: (editor, range) => at(editor, range).toggleBlockquote().run(),
  },
  {
    id: "code-block",
    label: "Khối mã",
    keywords: ["code", "ma nguon"],
    hint: "Mã nguồn giữ nguyên định dạng",
    run: (editor, range) => at(editor, range).toggleCodeBlock().run(),
  },
  {
    id: "math-block",
    label: "Công thức",
    keywords: ["math", "latex", "cong thuc"],
    hint: "Công thức LaTeX",
    run: (editor, range) => at(editor, range).insertContent({ type: "mathBlock" }).run(),
  },
  {
    id: "callout",
    label: "Khối nhấn mạnh",
    keywords: ["callout", "nhan manh", "luu y"],
    hint: "Khối thông tin có nền màu",
    run: (editor, range) =>
      at(editor, range)
        .insertContent({
          type: "callout",
          attrs: { level: "note" },
          content: [{ type: "paragraph" }],
        })
        .run(),
  },
  {
    id: "toggle",
    label: "Khối gấp mở",
    keywords: ["toggle", "gap mo", "details"],
    hint: "Khối thu gọn được",
    run: (editor, range) =>
      at(editor, range)
        .insertContent({
          type: "toggleBlock",
          content: [{ type: "paragraph" }],
        })
        .run(),
  },
  {
    id: "table",
    label: "Bảng",
    keywords: ["table", "bang"],
    hint: "Bảng 3×3 có hàng tiêu đề",
    run: (editor, range) =>
      at(editor, range).insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run(),
  },
  {
    id: "image",
    label: "Hình ảnh",
    keywords: ["image", "anh", "hinh"],
    hint: "Chèn ảnh từ kho tệp",
    run: (editor, range) => at(editor, range).insertContent({ type: "imageBlock" }).run(),
  },
  {
    id: "divider",
    label: "Đường kẻ ngang",
    keywords: ["divider", "hr", "duong ke"],
    hint: "Ngăn cách hai phần",
    run: (editor, range) => at(editor, range).setHorizontalRule().run(),
  },
];

/**
 * Lọc danh sách lệnh theo chữ người dùng gõ sau dấu gạch chéo.
 *
 * Khớp sau khi bỏ dấu cả hai bên, nên "tieu" ra "Tiêu đề 1". Trả về mảng rỗng khi không lệnh
 * nào khớp — người gọi dùng điều đó để đóng danh sách và giữ chữ như văn bản thường.
 */
export function filterCommands(query: string, commands = SLASH_COMMANDS): SlashCommand[] {
  return commands.filter((command) => matchesQuery(query, command.label, command.keywords));
}
