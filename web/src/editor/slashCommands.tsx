import { insertOrUpdateBlockForSlashMenu } from "@blocknote/core";
import type { DefaultReactSuggestionItem } from "@blocknote/react";

import { diagramEngines } from "./diagramRuntime";
import type { VietNotionEditor, VietNotionPartialBlock } from "./schema";
import { foldForMatch } from "./vietnamese";

/**
 * Danh sách lệnh gạch chéo.
 *
 * Cố ý **không** dùng `getDefaultReactSlashMenuItems` của BlockNote: danh sách sẵn có mở ra hai
 * mươi mấy mục, trong đó có những kiểu khối đợt MVP chưa làm, và nhãn tiếng Việt của nó
 * ("Tiêu đề H1") lệch với nhãn ứng dụng đang dùng. Ở đây liệt kê thẳng đúng các kiểu khối của
 * đợt MVP, nhưng việc chèn thì gọi `insertOrUpdateBlockForSlashMenu` của BlockNote, nên hành vi
 * chèn vẫn là hành vi của thư viện.
 */

/**
 * Một lệnh trong danh sách, kèm khóa ổn định để bài kiểm và `data-command` dùng.
 *
 * Nhãn hiện ra luôn là tiếng Việt (`title`), nhưng tìm được bằng ba đường: chữ tiếng Việt (có dấu
 * hay không dấu, qua `aliases`), tên tiếng Anh quen từ Notion (`en`: "heading 1", "to-do list",
 * "divider"…), và cú pháp tắt (`h1`, `ul`, `---`, `[]`).
 */
export type SlashCommand = DefaultReactSuggestionItem & { id: string; en?: string[] };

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
      en: ["text", "paragraph", "plain text", "body"],
      aliases: ["doan van", "van ban", "chu thuong"],
      group: "Văn bản",
      icon: icon("¶"),
      onItemClick: insert({ type: "paragraph" }),
    },
    {
      id: "heading-1",
      title: "Tiêu đề 1",
      subtext: "Tiêu đề cấp một",
      en: ["heading 1", "h1", "title", "large heading", "#"],
      aliases: ["tieu de 1", "tieu de lon", "de muc"],
      group: "Văn bản",
      icon: icon("H1"),
      onItemClick: insert({ type: "heading", props: { level: 1 } }),
    },
    {
      id: "heading-2",
      title: "Tiêu đề 2",
      subtext: "Tiêu đề cấp hai",
      en: ["heading 2", "h2", "subtitle", "medium heading", "##"],
      aliases: ["tieu de 2", "tieu de vua"],
      group: "Văn bản",
      icon: icon("H2"),
      onItemClick: insert({ type: "heading", props: { level: 2 } }),
    },
    {
      id: "heading-3",
      title: "Tiêu đề 3",
      subtext: "Tiêu đề cấp ba",
      en: ["heading 3", "h3", "small heading", "###"],
      aliases: ["tieu de 3", "tieu de nho"],
      group: "Văn bản",
      icon: icon("H3"),
      onItemClick: insert({ type: "heading", props: { level: 3 } }),
    },
    {
      id: "bullet-list",
      title: "Danh sách gạch đầu dòng",
      subtext: "Danh sách không thứ tự",
      en: ["bulleted list", "bullet list", "bullet", "unordered list", "ul", "list", "-"],
      aliases: ["danh sach", "gach dau dong", "dau cham"],
      group: "Danh sách",
      icon: icon("•"),
      onItemClick: insert({ type: "bulletListItem" }),
    },
    {
      id: "ordered-list",
      title: "Danh sách có số",
      subtext: "Danh sách đánh số",
      en: ["numbered list", "ordered list", "number list", "ol", "list", "1."],
      aliases: ["danh sach so", "danh so", "so thu tu"],
      group: "Danh sách",
      icon: icon("1."),
      onItemClick: insert({ type: "numberedListItem" }),
    },
    {
      id: "task-list",
      title: "Việc cần làm",
      subtext: "Danh sách có ô đánh dấu",
      en: ["to-do list", "todo", "to do", "task list", "task", "checklist", "checkbox", "[]"],
      aliases: ["viec can lam", "cong viec", "danh dau", "o danh dau"],
      group: "Danh sách",
      icon: icon("☑"),
      onItemClick: insert({ type: "checkListItem" }),
    },
    {
      id: "toggle",
      title: "Khối gấp mở",
      subtext: "Khối thu gọn được, chứa khối con",
      en: ["toggle list", "toggle", "collapse", "collapsible", "details", "accordion", ">"],
      aliases: ["khoi gap mo", "gap mo", "thu gon", "an hien"],
      group: "Danh sách",
      icon: icon("▸"),
      onItemClick: insert({ type: "toggleListItem" }),
    },
    {
      id: "blockquote",
      title: "Trích dẫn",
      subtext: "Khối trích dẫn",
      en: ["quote", "blockquote", "citation", "\""],
      aliases: ["trich dan", "loi trich"],
      group: "Khối",
      icon: icon("❝"),
      onItemClick: insert({ type: "quote" }),
    },
    {
      id: "code-block",
      title: "Khối mã",
      subtext: "Mã nguồn giữ nguyên định dạng",
      en: ["code", "code block", "snippet", "```"],
      aliases: ["khoi ma", "ma nguon", "doan ma"],
      group: "Khối",
      icon: icon("‹›"),
      onItemClick: insert({ type: "codeBlock" }),
    },
    {
      id: "math-block",
      title: "Công thức",
      subtext: "Công thức LaTeX",
      en: ["math", "equation", "block equation", "formula", "latex", "tex"],
      aliases: ["cong thuc", "phuong trinh", "toan"],
      group: "Khối",
      icon: icon("ƒ"),
      onItemClick: insert({ type: "math" }),
    },
    {
      id: "callout",
      title: "Khối nhấn mạnh",
      subtext: "Khối thông tin có nền màu",
      en: ["callout", "note", "info", "tip", "warning", "alert"],
      aliases: ["khoi nhan manh", "nhan manh", "luu y", "ghi chu", "canh bao"],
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
            en: ["mermaid", "diagram", "flowchart", "flow chart", "sequence diagram", "chart"],
            aliases: ["so do", "bieu do", "luu do"],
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
            en: ["plantuml", "uml", "diagram", "class diagram"],
            aliases: ["so do", "so do uml"],
            group: "Khối",
            icon: icon("◆"),
            onItemClick: insert({ type: "diagram", props: { engine: "plantuml" } }),
          },
        ]
      : []),
    {
      id: "canvas",
      title: "Bảng vẽ tự do",
      subtext: "Viết tay, vẽ hình, mũi tên, chữ, ảnh trên trang riêng toàn màn hình",
      en: ["canvas", "whiteboard", "board", "draw", "drawing", "excalidraw", "handwriting", "ink", "pen", "stylus", "sketch"],
      aliases: ["bang ve tu do", "bang ve", "ve", "ve tu do", "so do", "viet tay", "khung viet tay", "but", "net but"],
      group: "Khối",
      icon: icon("✎"),
      onItemClick: insert({ type: "canvas" }),
    },
    {
      id: "embed",
      title: "Nhúng",
      subtext: "YouTube, Figma, Google Docs hay một trang web; chỉ tải khi bấm",
      en: ["embed", "youtube", "video", "figma", "google docs", "iframe", "website", "link"],
      aliases: ["nhung", "chen trang web"],
      group: "Chèn",
      icon: icon("▶"),
      onItemClick: insert({ type: "embed" }),
    },
    {
      id: "table",
      title: "Bảng",
      subtext: "Bảng có hàng tiêu đề",
      en: ["table", "simple table", "grid", "spreadsheet"],
      aliases: ["bang", "bang bieu", "ke bang"],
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
      en: ["image", "picture", "photo", "img", "upload image"],
      aliases: ["hinh anh", "anh", "hinh", "tai anh"],
      group: "Chèn",
      icon: icon("▣"),
      onItemClick: insert({ type: "image" }),
    },
    {
      id: "divider",
      title: "Đường kẻ ngang",
      subtext: "Ngăn cách hai phần",
      en: ["divider", "separator", "horizontal rule", "hr", "line", "---"],
      aliases: ["duong ke ngang", "duong ke", "ke ngang", "phan cach"],
      group: "Chèn",
      icon: icon("—"),
      onItemClick: insert({ type: "divider" }),
    },
  ];
}

/**
 * Lọc và xếp hạng danh sách lệnh theo chữ người dùng gõ sau dấu gạch chéo.
 *
 * Không dùng `filterSuggestionItems` của BlockNote: nó so khớp nguyên chữ và giữ nguyên thứ tự,
 * nên gõ không dấu hay gõ tên tiếng Anh nhiều chữ ("heading 1") đều trượt, và Enter có thể chọn
 * nhầm mục đứng trước. Ở đây mỗi lệnh được chấm điểm, mục khớp nhất lên đầu để Enter chọn đúng:
 *
 * 1. trùng hẳn một tên (`h1`, "bảng", "divider");
 * 2. tên bắt đầu bằng chữ đã gõ ("tieu" → "Tiêu đề 1"), tên ngắn hơn đứng trước;
 * 3. bỏ dấu cách và gạch nối vẫn khớp ("todo" ↔ "to-do list");
 * 4. mọi từ đã gõ là đầu của một từ trong tên, không kể thứ tự ("list bullet");
 * 5. gõ sót chữ (từ 3 ký tự): các chữ đã gõ xuất hiện theo đúng thứ tự ("tbl" → "table",
 *    "bulet" → "bullet").
 *
 * Bằng điểm thì giữ thứ tự gốc. Chưa gõ gì thì trả nguyên danh sách theo nhóm; đã gõ thì trả
 * danh sách phẳng theo điểm (đầu mục nhóm không còn nghĩa khi thứ tự đã đổi). Không lệnh nào
 * khớp thì trả mảng rỗng — danh sách tự đóng.
 */
/** Lệnh cần máy chủ: viết thử khi chưa đăng nhập không dùng được. */
const NEEDS_ACCOUNT = new Set(["image", "diagram-plantuml"]);

/**
 * Lệnh gạch chéo cho màn viết thử khi chưa đăng nhập: bỏ các lệnh cần máy chủ (ảnh vào kho tệp,
 * PlantUML dựng ở máy chủ), thay bằng một mục "cần đăng nhập" để người dùng biết tính năng có, chỉ
 * cần đăng nhập. Bấm mục đó thì gọi `onLocked`.
 */
export function guestSlashCommands(editor: VietNotionEditor, onLocked: (feature: string) => void): SlashCommand[] {
  return [
    ...slashCommands(editor).filter((command) => !NEEDS_ACCOUNT.has(command.id)),
    {
      id: "image-locked",
      title: "Hình ảnh",
      subtext: "Cần đăng nhập để chèn ảnh",
      en: ["image", "picture", "photo", "img", "upload image"],
      aliases: ["hinh anh", "anh", "hinh", "tai anh"],
      group: "Chèn",
      icon: icon("🔒"),
      onItemClick: () => onLocked("Chèn ảnh"),
    },
  ];
}

export function filterCommands(query: string, commands: SlashCommand[]): SlashCommand[] {
  const needle = foldForMatch(query);
  if (needle === "") return commands;
  return commands
    .map((command, order) => ({ command, order, score: scoreCommand(needle, command) }))
    .filter((entry) => entry.score > 0)
    .sort((a, b) => b.score - a.score || a.order - b.order)
    .map(({ command }) => ({ ...command, group: undefined }));
}

/** Điểm khớp của một lệnh với truy vấn đã chuẩn hoá; 0 là không khớp. */
export function scoreCommand(needle: string, command: SlashCommand): number {
  const names = [command.title, ...(command.en ?? []), ...(command.aliases ?? [])];
  let best = 0;
  names.forEach((name, index) => {
    // Nhãn tiếng Việt hiện ra được ưu tiên nhẹ khi điểm ngang nhau.
    const bonus = index === 0 ? 2 : 0;
    const score = scoreName(needle, foldForMatch(name));
    if (score > 0) best = Math.max(best, score + bonus);
  });
  return best;
}

const compact = (text: string) => text.replace(/[\s-]+/g, "");

function scoreName(needle: string, name: string): number {
  if (name === needle) return 1000;
  if (name.startsWith(needle)) return 800 - Math.min(name.length - needle.length, 100);
  const [n, h] = [compact(needle), compact(name)];
  if (n && h === n) return 750;
  if (n && h.startsWith(n)) return 700 - Math.min(h.length - n.length, 100);
  const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const tokens = needle.split(" ").filter(Boolean);
  if (tokens.length > 0 && tokens.every((token) => words.some((word) => word.startsWith(token)))) {
    return 500;
  }
  if (n.length >= 3 && h[0] === n[0]) {
    let at = 0;
    let gaps = 0;
    for (const char of n) {
      const found = h.indexOf(char, at);
      if (found < 0) return 0;
      gaps += found - at;
      at = found + 1;
    }
    // Chữ sót quá nhiều thì không còn là gõ sót mà là trùng ngẫu nhiên.
    if (gaps <= Math.max(2, n.length)) return 200 - gaps;
  }
  return 0;
}
