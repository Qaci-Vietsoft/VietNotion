import { insertOrUpdateBlockForSlashMenu } from "@blocknote/core";
import type { DefaultReactSuggestionItem } from "@blocknote/react";

import { diagramEngines } from "./diagramRuntime";
import type { VietNotionEditor, VietNotionPartialBlock } from "./schema";
import { matchesQuery } from "./vietnamese";

/**
 * Danh sách lệnh gạch chéo.
 *
 * Cố ý **không** dùng `getDefaultReactSlashMenuItems` của BlockNote: danh sách sẵn có mở ra hai
 * mươi mấy mục, trong đó có những kiểu khối đợt MVP chưa làm, và nhãn tiếng Việt của nó
 * ("Tiêu đề H1") lệch với nhãn ứng dụng đang dùng. Ở đây liệt kê thẳng đúng các kiểu khối của
 * đợt MVP, nhưng việc chèn thì gọi `insertOrUpdateBlockForSlashMenu` của BlockNote, nên hành vi
 * chèn vẫn là hành vi của thư viện.
 */

/** Một lệnh trong danh sách, kèm khóa ổn định để bài kiểm và `data-command` dùng. */
export type SlashCommand = DefaultReactSuggestionItem & { id: string };

function icon(glyph: string) {
  return (
    <span className="vn-slash-icon" aria-hidden="true">
      {glyph}
    </span>
  );
}

/**
 * Lệnh gạch chéo cho một khung soạn thảo.
 *
 * Nhận `editor` vì mỗi lệnh phải chèn vào đúng khung đang soạn.
 */
export function slashCommands(editor: VietNotionEditor): SlashCommand[] {
  const insert = (block: VietNotionPartialBlock) => () =>
    void insertOrUpdateBlockForSlashMenu(editor, block);

  return [
    {
      id: "paragraph",
      title: "Văn bản",
      subtext: "Đoạn văn thường",
      aliases: ["doan", "paragraph", "text", "van ban"],
      group: "Văn bản",
      icon: icon("¶"),
      onItemClick: insert({ type: "paragraph" }),
    },
    {
      id: "heading-1",
      title: "Tiêu đề 1",
      subtext: "Tiêu đề cấp một",
      aliases: ["h1", "heading", "tieu de"],
      group: "Văn bản",
      icon: icon("H1"),
      onItemClick: insert({ type: "heading", props: { level: 1 } }),
    },
    {
      id: "heading-2",
      title: "Tiêu đề 2",
      subtext: "Tiêu đề cấp hai",
      aliases: ["h2", "heading", "tieu de"],
      group: "Văn bản",
      icon: icon("H2"),
      onItemClick: insert({ type: "heading", props: { level: 2 } }),
    },
    {
      id: "heading-3",
      title: "Tiêu đề 3",
      subtext: "Tiêu đề cấp ba",
      aliases: ["h3", "heading", "tieu de"],
      group: "Văn bản",
      icon: icon("H3"),
      onItemClick: insert({ type: "heading", props: { level: 3 } }),
    },
    {
      id: "bullet-list",
      title: "Danh sách gạch đầu dòng",
      subtext: "Danh sách không thứ tự",
      aliases: ["bullet", "ul", "danh sach"],
      group: "Danh sách",
      icon: icon("•"),
      onItemClick: insert({ type: "bulletListItem" }),
    },
    {
      id: "ordered-list",
      title: "Danh sách có số",
      subtext: "Danh sách đánh số",
      aliases: ["ordered", "ol", "so", "danh sach"],
      group: "Danh sách",
      icon: icon("1."),
      onItemClick: insert({ type: "numberedListItem" }),
    },
    {
      id: "task-list",
      title: "Việc cần làm",
      subtext: "Danh sách có ô đánh dấu",
      aliases: ["todo", "task", "checkbox", "viec"],
      group: "Danh sách",
      icon: icon("☑"),
      onItemClick: insert({ type: "checkListItem" }),
    },
    {
      id: "toggle",
      title: "Khối gấp mở",
      subtext: "Khối thu gọn được, chứa khối con",
      aliases: ["toggle", "gap mo", "details"],
      group: "Danh sách",
      icon: icon("▸"),
      onItemClick: insert({ type: "toggleListItem" }),
    },
    {
      id: "blockquote",
      title: "Trích dẫn",
      subtext: "Khối trích dẫn",
      aliases: ["quote", "trich"],
      group: "Khối",
      icon: icon("❝"),
      onItemClick: insert({ type: "quote" }),
    },
    {
      id: "code-block",
      title: "Khối mã",
      subtext: "Mã nguồn giữ nguyên định dạng",
      aliases: ["code", "ma nguon"],
      group: "Khối",
      icon: icon("‹›"),
      onItemClick: insert({ type: "codeBlock" }),
    },
    {
      id: "math-block",
      title: "Công thức",
      subtext: "Công thức LaTeX",
      aliases: ["math", "latex", "cong thuc"],
      group: "Khối",
      icon: icon("ƒ"),
      onItemClick: insert({ type: "math" }),
    },
    {
      id: "callout",
      title: "Khối nhấn mạnh",
      subtext: "Khối thông tin có nền màu",
      aliases: ["callout", "nhan manh", "luu y"],
      group: "Khối",
      icon: icon("ℹ"),
      onItemClick: insert({ type: "callout", props: { level: "note" } }),
    },
    ...(diagramEngines().includes("mermaid")
      ? [
          {
            id: "diagram-mermaid",
            title: "Sơ đồ Mermaid",
            subtext: "Sơ đồ viết bằng chữ, dựng ngay trên máy bạn",
            aliases: ["mermaid", "so do", "diagram", "flowchart", "bieu do"],
            group: "Khối",
            icon: icon("◇"),
            onItemClick: insert({ type: "diagram", props: { engine: "mermaid" } }),
          },
        ]
      : []),
    // Quản trị viên tắt PlantUML cho không gian thì lệnh này không còn trong danh sách.
    ...(diagramEngines().includes("plantuml")
      ? [
          {
            id: "diagram-plantuml",
            title: "Sơ đồ PlantUML",
            subtext: "Sơ đồ UML, dựng ở máy chủ",
            aliases: ["plantuml", "uml", "so do", "diagram"],
            group: "Khối",
            icon: icon("◆"),
            onItemClick: insert({ type: "diagram", props: { engine: "plantuml" } }),
          },
        ]
      : []),
    {
      id: "handwriting",
      title: "Khung viết tay",
      subtext: "Viết tay bằng bút cảm ứng, lưu theo nét",
      aliases: ["handwriting", "viet tay", "but", "ink", "ve"],
      group: "Khối",
      icon: icon("✒"),
      onItemClick: insert({ type: "handwriting" }),
    },
    {
      id: "canvas",
      title: "Bảng vẽ tự do",
      subtext: "Trang riêng toàn màn hình, không gian vẽ vô tận: bút, hình, mũi tên, chữ",
      aliases: ["canvas", "bang ve", "ve", "excalidraw", "whiteboard", "so do", "viet tay"],
      group: "Khối",
      icon: icon("✎"),
      onItemClick: insert({ type: "canvas" }),
    },
    {
      id: "embed",
      title: "Nhúng",
      subtext: "YouTube, Figma, Google Docs hay một trang web; chỉ tải khi bấm",
      aliases: ["embed", "nhung", "youtube", "figma", "video", "link"],
      group: "Chèn",
      icon: icon("▶"),
      onItemClick: insert({ type: "embed" }),
    },
    {
      id: "table",
      title: "Bảng",
      subtext: "Bảng có hàng tiêu đề",
      aliases: ["table", "bang"],
      group: "Chèn",
      icon: icon("▦"),
      onItemClick: insert({
        type: "table",
        content: {
          type: "tableContent",
          headerRows: 1,
          rows: [
            { cells: ["", "", ""] },
            { cells: ["", "", ""] },
            { cells: ["", "", ""] },
          ],
        },
      }),
    },
    {
      id: "image",
      title: "Hình ảnh",
      subtext: "Chèn ảnh từ kho tệp",
      aliases: ["image", "anh", "hinh"],
      group: "Chèn",
      icon: icon("▣"),
      onItemClick: insert({ type: "image" }),
    },
    {
      id: "divider",
      title: "Đường kẻ ngang",
      subtext: "Ngăn cách hai phần",
      aliases: ["divider", "hr", "duong ke"],
      group: "Chèn",
      icon: icon("—"),
      onItemClick: insert({ type: "divider" }),
    },
  ];
}

/**
 * Lọc danh sách lệnh theo chữ người dùng gõ sau dấu gạch chéo.
 *
 * Dùng [`matchesQuery`] chứ **không** dùng `filterSuggestionItems` của BlockNote: bộ lọc của
 * thư viện so khớp nguyên chữ, còn đặc tả đòi gõ không dấu cũng ra lệnh có dấu ("tieu" →
 * "Tiêu đề 1"). Trả về mảng rỗng khi không lệnh nào khớp — danh sách tự đóng khi không có mục.
 */
export function filterCommands(query: string, commands: SlashCommand[]): SlashCommand[] {
  return commands.filter((command) =>
    matchesQuery(query, command.title, command.aliases ?? []),
  );
}
