import type { JSONContent } from "@tiptap/core";

/**
 * Bộ đọc Markdown rất gọn, chỉ phục vụ việc dán: đủ các khối đợt MVP (tiêu đề, danh sách,
 * việc cần làm, trích dẫn, khối mã, công thức, bảng, đường kẻ) và ba dấu nhấn mạnh trong dòng.
 *
 * Cố ý **không** dùng thư viện Markdown đầy đủ: ở đây chỉ cần đúng thứ tự khối và không được
 * biến chữ Việt có dấu thành gì khác, nên một bộ đọc theo dòng dễ kiểm hơn nhiều.
 */

const HEADING = /^(#{1,6})\s+(.*)$/;
const BULLET = /^\s*[-*+]\s+(.*)$/;
const TASK = /^\s*[-*+]\s+\[([ xX])\]\s+(.*)$/;
const ORDERED = /^\s*\d+[.)]\s+(.*)$/;
const QUOTE = /^\s*>\s?(.*)$/;
const FENCE = /^\s*```\s*([\w+-]*)\s*$/;
const MATH_FENCE = /^\s*\$\$\s*$/;
const RULE = /^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/;
const TABLE_ROW = /^\s*\|(.+)\|\s*$/;
const TABLE_DIVIDER = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/;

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

/** Tách một dòng thành các đoạn chữ kèm dấu nhấn mạnh. Chữ còn lại giữ nguyên từng ký tự. */
export function parseInline(text: string): JSONContent[] {
  if (text === "") return [];
  const patterns: Array<[RegExp, string]> = [
    [CODE, "code"],
    [BOLD, "bold"],
    [ITALIC, "italic"],
  ];
  let best: { index: number; length: number; inner: string; mark: string } | null = null;
  for (const [pattern, mark] of patterns) {
    const match = pattern.exec(text);
    if (!match || match.index === undefined) continue;
    if (!best || match.index < best.index) {
      best = { index: match.index, length: match[0].length, inner: match[1], mark };
    }
  }
  if (!best) return [{ type: "text", text }];
  const before = text.slice(0, best.index);
  const after = text.slice(best.index + best.length);
  return [
    ...parseInline(before),
    { type: "text", text: best.inner, marks: [{ type: best.mark }] },
    ...parseInline(after),
  ];
}

function paragraph(text: string): JSONContent {
  const content = parseInline(text);
  return content.length ? { type: "paragraph", content } : { type: "paragraph" };
}

function cellsOf(line: string): string[] {
  const match = TABLE_ROW.exec(line);
  const inner = match ? match[1] : line;
  return inner.split("|").map((cell) => cell.trim());
}

function tableRow(cells: string[], header: boolean): JSONContent {
  return {
    type: "tableRow",
    content: cells.map((cell) => ({
      type: header ? "tableHeader" : "tableCell",
      content: [paragraph(cell)],
    })),
  };
}

/** Chuyển một đoạn Markdown thành danh sách khối TipTap, giữ nguyên thứ tự trong văn bản dán. */
export function parseMarkdownBlocks(input: string): JSONContent[] {
  const lines = input.replace(/\r\n?/g, "\n").split("\n");
  const blocks: JSONContent[] = [];
  let index = 0;

  while (index < lines.length) {
    const line = lines[index];

    if (line.trim() === "") {
      index += 1;
      continue;
    }

    const fence = FENCE.exec(line);
    if (fence) {
      const language = fence[1] || null;
      const body: string[] = [];
      index += 1;
      while (index < lines.length && !FENCE.test(lines[index])) {
        body.push(lines[index]);
        index += 1;
      }
      index += 1;
      const text = body.join("\n");
      blocks.push({
        type: "codeBlock",
        attrs: { language },
        ...(text ? { content: [{ type: "text", text }] } : {}),
      });
      continue;
    }

    if (MATH_FENCE.test(line)) {
      const body: string[] = [];
      index += 1;
      while (index < lines.length && !MATH_FENCE.test(lines[index])) {
        body.push(lines[index]);
        index += 1;
      }
      index += 1;
      const text = body.join("\n");
      blocks.push({
        type: "mathBlock",
        ...(text ? { content: [{ type: "text", text }] } : {}),
      });
      continue;
    }

    if (RULE.test(line) && !BULLET.test(line)) {
      blocks.push({ type: "horizontalRule" });
      index += 1;
      continue;
    }

    const heading = HEADING.exec(line);
    if (heading) {
      blocks.push({
        type: "heading",
        attrs: { level: heading[1].length },
        content: parseInline(heading[2]),
      });
      index += 1;
      continue;
    }

    if (TABLE_ROW.test(line)) {
      const rows: string[] = [];
      while (index < lines.length && TABLE_ROW.test(lines[index])) {
        rows.push(lines[index]);
        index += 1;
      }
      const hasHeader = rows.length > 1 && TABLE_DIVIDER.test(rows[1]);
      const body = hasHeader ? [rows[0], ...rows.slice(2)] : rows;
      blocks.push({
        type: "table",
        content: body.map((row, position) => tableRow(cellsOf(row), hasHeader && position === 0)),
      });
      continue;
    }

    if (TASK.test(line)) {
      const items: JSONContent[] = [];
      while (index < lines.length && TASK.test(lines[index])) {
        const match = TASK.exec(lines[index])!;
        items.push({
          type: "taskItem",
          attrs: { checked: match[1].toLowerCase() === "x" },
          content: [paragraph(match[2])],
        });
        index += 1;
      }
      blocks.push({ type: "taskList", content: items });
      continue;
    }

    if (BULLET.test(line)) {
      const items: JSONContent[] = [];
      while (index < lines.length && BULLET.test(lines[index]) && !TASK.test(lines[index])) {
        items.push({ type: "listItem", content: [paragraph(BULLET.exec(lines[index])![1])] });
        index += 1;
      }
      blocks.push({ type: "bulletList", content: items });
      continue;
    }

    if (ORDERED.test(line)) {
      const items: JSONContent[] = [];
      while (index < lines.length && ORDERED.test(lines[index])) {
        items.push({ type: "listItem", content: [paragraph(ORDERED.exec(lines[index])![1])] });
        index += 1;
      }
      blocks.push({ type: "orderedList", content: items });
      continue;
    }

    if (QUOTE.test(line)) {
      const body: string[] = [];
      while (index < lines.length && QUOTE.test(lines[index])) {
        body.push(QUOTE.exec(lines[index])![1]);
        index += 1;
      }
      blocks.push({ type: "blockquote", content: body.map(paragraph) });
      continue;
    }

    const body: string[] = [];
    while (
      index < lines.length &&
      lines[index].trim() !== "" &&
      !HEADING.test(lines[index]) &&
      !BULLET.test(lines[index]) &&
      !ORDERED.test(lines[index]) &&
      !QUOTE.test(lines[index]) &&
      !FENCE.test(lines[index]) &&
      !MATH_FENCE.test(lines[index]) &&
      !TABLE_ROW.test(lines[index])
    ) {
      body.push(lines[index]);
      index += 1;
    }
    blocks.push(paragraph(body.join(" ")));
  }

  return blocks;
}
