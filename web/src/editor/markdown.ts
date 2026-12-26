/**
 * Phần Markdown mà BlockNote không làm thay được.
 *
 * Việc đọc Markdown nhiều dòng thành khối đã do `editor.tryParseMarkdownToBlocks` lo (remark,
 * nằm trong `@blocknote/core`), nên bộ đọc theo dòng viết tay trước đây không còn nữa. Còn lại
 * đúng hai việc:
 *
 * - [`looksLikeMarkdown`]: quyết định dán thành nhiều khối hay dán vào trong khối đang soạn;
 * - [`parseInlineStyles`]: đọc dấu nhấn mạnh trong **một dòng** nội dung khối của máy chủ, vì
 *   `page_blocks.content` giữ một dòng Markdown nhẹ chứ không giữ cấu trúc inline.
 */

const HEADING = /^(#{1,6})\s+(.*)$/;
const BULLET = /^\s*[-*+]\s+(.*)$/;
const TASK = /^\s*[-*+]\s+\[([ xX])\]\s+(.*)$/;
const ORDERED = /^\s*\d+[.)]\s+(.*)$/;
const QUOTE = /^\s*>\s?(.*)$/;
const FENCE = /^\s*```\s*([\w+-]*)\s*$/;
const RULE = /^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/;
const TABLE_ROW = /^\s*\|(.+)\|\s*$/;

/** Dấu mở và đóng của một khối công thức dán vào. */
export const MATH_FENCE = /^\s*\$\$\s*$/;

/** Có dấu hiệu Markdown mở đầu khối nào không. Quyết định dán thành khối hay dán vào trong khối. */
export function looksLikeMarkdown(text: string): boolean {
  const lines = text.split(/\r?\n/);
  if (lines.length > 1) return true;
  return lines.some(
    (line) =>
      HEADING.test(line) ||
      TASK.test(line) ||
      BULLET.test(line) ||
      ORDERED.test(line) ||
      QUOTE.test(line) ||
      FENCE.test(line) ||
      RULE.test(line) ||
      TABLE_ROW.test(line),
  );
}

const BOLD = /\*\*([^*]+)\*\*/;
const ITALIC = /(?<!\*)\*([^*]+)\*(?!\*)/;
const CODE = /`([^`]+)`/;
const STRIKE = /~~(.+?)~~/;
const UNDERLINE = /<u>(.+?)<\/u>/;
const COLOR = /<span((?: data-(?:text|background)-color="[a-z]+")+)>(.+?)<\/span>/;

/** Một đoạn chữ của BlockNote: chữ kèm các kiểu đang bật. */
export interface StyledText {
  type: "text";
  text: string;
  styles: Record<string, string | true>;
}

type Styles = StyledText["styles"];

/**
 * Tách một dòng thành các đoạn chữ kèm dấu nhấn mạnh, theo đúng hình dạng nội dung inline của
 * BlockNote. Chữ còn lại giữ nguyên từng ký tự — quan trọng với tiếng Việt có dấu.
 *
 * Đọc đúng những gì [`inlineToMarkdown`] ở `serialize.ts` viết ra, nên đi và về không lệch:
 * `**đậm**`, `*nghiêng*`, `` `mã` `` ở trong cùng; `~~gạch ngang~~`, `<u>gạch chân</u>` và thẻ
 * `span` màu bọc ngoài, nên phần bên trong được đọc tiếp và mang thêm kiểu của lớp ngoài.
 */
export function parseInlineStyles(text: string, inherited: Styles = {}): StyledText[] {
  if (text === "") return [];
  const patterns: Array<[RegExp, string]> = [
    [CODE, "code"],
    [COLOR, "color"],
    [UNDERLINE, "underline"],
    [STRIKE, "strike"],
    [BOLD, "bold"],
    [ITALIC, "italic"],
  ];
  let best: { index: number; length: number; match: RegExpExecArray; style: string } | null = null;
  for (const [pattern, style] of patterns) {
    const match = pattern.exec(text);
    if (!match || match.index === undefined) continue;
    if (!best || match.index < best.index) {
      best = { index: match.index, length: match[0].length, match, style };
    }
  }
  if (!best) return [{ type: "text", text, styles: { ...inherited } }];
  const before = text.slice(0, best.index);
  const after = text.slice(best.index + best.length);
  let middle: StyledText[];
  if (best.style === "color") {
    const styles: Styles = { ...inherited };
    for (const [, kind, value] of best.match[1].matchAll(/data-(text|background)-color="([a-z]+)"/g)) {
      styles[kind === "text" ? "textColor" : "backgroundColor"] = value;
    }
    middle = parseInlineStyles(best.match[2], styles);
  } else if (best.style === "underline" || best.style === "strike") {
    middle = parseInlineStyles(best.match[1], { ...inherited, [best.style]: true });
  } else {
    middle = [{ type: "text", text: best.match[1], styles: { ...inherited, [best.style]: true } }];
  }
  return [...parseInlineStyles(before, inherited), ...middle, ...parseInlineStyles(after, inherited)];
}

/**
 * Cắt văn bản dán thành các đoạn, tách riêng những khối công thức `$$…$$`.
 *
 * BlockNote đọc Markdown bằng remark, mà remark không biết khối công thức của VietNotion, nên
 * phần công thức được lấy ra trước rồi phần còn lại mới đưa cho BlockNote đọc.
 */
export function splitMathFences(text: string): Array<
  { kind: "markdown"; text: string } | { kind: "math"; text: string }
> {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  const parts: Array<{ kind: "markdown" | "math"; text: string }> = [];
  let buffer: string[] = [];

  const flush = () => {
    const joined = buffer.join("\n");
    if (joined.trim() !== "") parts.push({ kind: "markdown", text: joined });
    buffer = [];
  };

  let index = 0;
  while (index < lines.length) {
    if (!MATH_FENCE.test(lines[index])) {
      buffer.push(lines[index]);
      index += 1;
      continue;
    }
    // Chỉ coi là khối công thức khi có dấu đóng; `$$` lẻ là chữ thường.
    let close = index + 1;
    while (close < lines.length && !MATH_FENCE.test(lines[close])) close += 1;
    if (close >= lines.length) {
      buffer.push(lines[index]);
      index += 1;
      continue;
    }
    flush();
    parts.push({ kind: "math", text: lines.slice(index + 1, close).join("\n") });
    index = close + 1;
  }
  flush();
  return parts;
}
