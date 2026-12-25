import type { ServerBlock } from "../editor/serialize";

/**
 * Phần chữ thuần của sửa chung thời gian thực — không đụng DOM, không đụng mạng, để kiểm được.
 *
 * Máy chủ giữ cả trang là **một chuỗi chữ**, mỗi dòng một khối (xem `collab/doc.rs`). Ba chuyện cần
 * làm đúng ở đây:
 *
 * 1. Thứ tự dòng phải đúng thứ tự máy chủ dựng: `ORDER BY position, id` trên cả trang (không theo
 *    cây), nếu không vị trí chữ lệch khỏi máy chủ.
 * 2. Vị trí con trỏ trên kênh là **byte UTF-8** (yrs đếm byte), còn chuỗi JS đếm đơn vị UTF-16;
 *    tiếng Việt có dấu nên hai thứ lệch nhau ngay ở chữ đầu tiên.
 * 3. Sửa nhỏ nhất giữa hai chuỗi: chỉ phần giữa đổi mới gửi, để hai người gõ ở hai chỗ khác nhau
 *    không đè nhau.
 */

export interface Splice {
  /** Vị trí (đơn vị UTF-16) bắt đầu xoá/chèn. */
  index: number;
  /** Số đơn vị UTF-16 bị xoá. */
  remove: number;
  /** Chữ chèn vào. */
  insert: string;
}

const isHigh = (code: number) => code >= 0xd800 && code <= 0xdbff;
const isLow = (code: number) => code >= 0xdc00 && code <= 0xdfff;

/** Sửa nhỏ nhất biến `from` thành `to` (phần đầu và phần cuối giống nhau giữ nguyên), `null` nếu y hệt. */
export function diffSplice(from: string, to: string): Splice | null {
  if (from === to) return null;
  const max = Math.min(from.length, to.length);
  let start = 0;
  while (start < max && from.charCodeAt(start) === to.charCodeAt(start)) start += 1;
  // Không cắt đôi một ký tự cặp thay thế (emoji): lùi về trước nó.
  if (start > 0 && start < max + 1 && isHigh(from.charCodeAt(start - 1))) start -= 1;
  let end = 0;
  while (
    end < max - start &&
    from.charCodeAt(from.length - 1 - end) === to.charCodeAt(to.length - 1 - end)
  ) {
    end += 1;
  }
  if (end > 0 && isLow(from.charCodeAt(from.length - end))) end -= 1;
  return {
    index: start,
    remove: from.length - start - end,
    insert: to.slice(start, to.length - end),
  };
}

/** Áp một sửa lên chuỗi. */
export function applySplice(text: string, splice: Splice): string {
  return text.slice(0, splice.index) + splice.insert + text.slice(splice.index + splice.remove);
}

/**
 * Đưa một vị trí của chuỗi cũ sang chuỗi sau khi `splice` được áp. Vị trí nằm trong đoạn bị thay
 * thì về cuối đoạn chèn (đúng với người đang gõ ngay đó).
 */
export function mapIndex(index: number, splice: Splice): number {
  if (index <= splice.index) return index;
  if (index >= splice.index + splice.remove) return index - splice.remove + splice.insert.length;
  return splice.index + splice.insert.length;
}

/** Số byte UTF-8 của `text`. */
export function utf8Length(text: string): number {
  let bytes = 0;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    if (code < 0x80) bytes += 1;
    else if (code < 0x800) bytes += 2;
    else if (isHigh(code) && i + 1 < text.length && isLow(text.charCodeAt(i + 1))) {
      bytes += 4;
      i += 1;
    } else bytes += 3;
  }
  return bytes;
}

/** Vị trí UTF-16 → byte UTF-8 trong `text`. */
export function byteOffset(text: string, index: number): number {
  return utf8Length(text.slice(0, Math.max(0, Math.min(index, text.length))));
}

/** Byte UTF-8 → vị trí UTF-16; byte rơi giữa một ký tự thì làm tròn xuống đầu ký tự đó. */
export function indexOfByte(text: string, bytes: number): number {
  let used = 0;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    let size = 3;
    let width = 1;
    if (code < 0x80) size = 1;
    else if (code < 0x800) size = 2;
    else if (isHigh(code) && i + 1 < text.length && isLow(text.charCodeAt(i + 1))) {
      size = 4;
      width = 2;
    }
    if (used + size > bytes) return i;
    used += size;
    i += width - 1;
  }
  return text.length;
}

/** Khối theo đúng thứ tự máy chủ dựng chữ cả trang. */
export function serverOrder<T extends { id: number; position: number }>(blocks: T[]): T[] {
  return [...blocks].sort((a, b) => a.position - b.position || a.id - b.id);
}

/** Chữ cả trang như máy chủ dựng: nội dung các khối nối bằng `\n`. */
export function bodyText(blocks: Pick<ServerBlock, "id" | "position" | "content">[]): string {
  return serverOrder(blocks)
    .map((block) => block.content)
    .join("\n");
}

/** Vị trí (UTF-16) của dòng `line` trong `text`, và dòng chứa vị trí `index`. */
export function lineOf(text: string, index: number): { line: number; column: number } {
  const at = Math.max(0, Math.min(index, text.length));
  let line = 0;
  let last = -1;
  for (let i = text.indexOf("\n"); i !== -1 && i < at; i = text.indexOf("\n", i + 1)) {
    line += 1;
    last = i;
  }
  return { line, column: at - (last + 1) };
}

/** Vị trí (UTF-16) đầu dòng `line`; quá số dòng thì cuối chuỗi. */
export function lineStart(text: string, line: number): number {
  let at = 0;
  for (let n = 0; n < line; n += 1) {
    const next = text.indexOf("\n", at);
    if (next === -1) return text.length;
    at = next + 1;
  }
  return at;
}

/** Tiền tố Markdown của một dòng khối (`# `, `- `, `> `) theo kiểu khối của máy chủ. */
export function linePrefix(type: string, props: Record<string, unknown> | undefined): string {
  switch (type) {
    case "heading":
      return `${"#".repeat(Number(props?.level ?? 1))} `;
    case "bulleted_list":
    case "numbered_list":
    case "todo":
      return "- ";
    case "quote":
      return "> ";
    default:
      return "";
  }
}

/** Kiểu khối mà chữ trong dòng chính là chữ người dùng gõ (một dòng, có dấu nhấn mạnh). */
export const INLINE_TYPES = new Set([
  "paragraph",
  "heading",
  "bulleted_list",
  "numbered_list",
  "todo",
  "toggle",
  "quote",
  "callout",
]);

/** Dấu nhấn mạnh trong một dòng (xem `inlineToMarkdown` ở `serialize.ts`): không phải chữ hiển thị. */
const MARKERS = /\*\*|\*|`|~~|<\/?u>|<span(?: data-(?:text|background)-color="[a-z]+")+>|<\/span>/g;

/** Số ký tự hiển thị của đoạn Markdown nhẹ (bỏ dấu nhấn mạnh). */
function plainLength(markdown: string): number {
  return markdown.replace(MARKERS, "").length;
}

/** Cột trong dòng Markdown (sau tiền tố) → vị trí trong chữ hiển thị. */
export function markdownToPlain(rest: string, column: number): number {
  return plainLength(rest.slice(0, Math.max(0, Math.min(column, rest.length))));
}

/** Vị trí trong chữ hiển thị → cột trong dòng Markdown (sau tiền tố), đứng sau các dấu đã mở. */
export function plainToMarkdown(rest: string, plain: number): number {
  if (plain <= 0) return 0;
  for (let column = 0; column <= rest.length; column += 1) {
    if (plainLength(rest.slice(0, column)) >= plain) return column;
  }
  return rest.length;
}

/**
 * Gộp 3 bên khi không còn lịch sử CRDT chung: `base` là chữ lúc tách ra, `mine` là chữ của mình,
 * `theirs` là chữ máy chủ. Hai sửa ở hai chỗ khác nhau thì giữ cả hai; đè lên nhau thì giữ bản
 * máy chủ và **chèn thêm** chữ mới của mình vào chỗ tương ứng (thà dư một câu còn hơn mất chữ).
 */
export function merge3(base: string, mine: string, theirs: string): string {
  if (mine === base || mine === theirs) return theirs;
  if (theirs === base) return mine;
  const a = diffSplice(base, mine)!;
  const b = diffSplice(base, theirs)!;
  const aEnd = a.index + a.remove;
  const bEnd = b.index + b.remove;
  if (aEnd <= b.index) {
    // Sửa của mình đứng trước: áp bản máy chủ lên chuỗi của mình, dịch vị trí đúng bằng độ lệch.
    return applySplice(mine, { ...b, index: b.index - a.remove + a.insert.length });
  }
  if (bEnd <= a.index) {
    return applySplice(theirs, { ...a, index: a.index - b.remove + b.insert.length });
  }
  return applySplice(theirs, { index: mapIndex(a.index, b), remove: 0, insert: a.insert });
}

/** Chữ hiển thị của đoạn Markdown nhẹ (bỏ dấu nhấn mạnh). */
export function plainOf(markdown: string): string {
  return markdown.replace(MARKERS, "");
}
