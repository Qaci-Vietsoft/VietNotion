import type { JSONContent } from "@tiptap/core";

import { parseInline } from "./markdown";

/**
 * Chuyển đổi hai chiều giữa tài liệu TipTap và chuỗi khối của máy chủ.
 *
 * Quy ước quan trọng: `page_blocks.content` giữ **một dòng Markdown nhẹ** (`# Tiêu đề`,
 * `- Mục một`, `| a | b |`), đúng như `crates/server/src/search_data/blocks.rs` đọc. Nhờ vậy
 * xuất Markdown/HTML/PDF và tìm kiếm thấy đúng nội dung mà không cần thêm cột nào.
 *
 * Giới hạn đã biết: dấu nhấn mạnh trong dòng chỉ giữ được ba loại Markdown có thể viết lại
 * (`**đậm**`, `*nghiêng*`, `` `mã` ``); gạch ngang và liên kết chưa được giữ.
 */

export interface ServerBlock {
  id: number;
  type: string;
  content: string;
  props: Record<string, unknown>;
  parent_block_id: number | null;
  position: number;
}

/** Một khối sắp được ghi: chưa có định danh, có thể mang theo khối con. */
export interface DraftBlock {
  type: string;
  content: string;
  props: Record<string, unknown>;
  children?: DraftBlock[];
}

function inlineToMarkdown(content: JSONContent[] | undefined): string {
  if (!content) return "";
  return content
    .map((node) => {
      if (node.type === "hardBreak") return " ";
      const text = node.text ?? "";
      const marks = (node.marks ?? []).map((mark) => mark.type);
      if (marks.includes("code")) return `\`${text}\``;
      let out = text;
      if (marks.includes("bold")) out = `**${out}**`;
      if (marks.includes("italic")) out = `*${out}*`;
      return out;
    })
    .join("");
}

function textOf(node: JSONContent): string {
  if (node.text) return node.text;
  return (node.content ?? []).map(textOf).join("");
}

function listItemText(item: JSONContent): string {
  const paragraph = (item.content ?? []).find((child) => child.type === "paragraph");
  return inlineToMarkdown(paragraph?.content);
}

function tableBlocks(node: JSONContent): DraftBlock[] {
  const rows = node.content ?? [];
  const blocks: DraftBlock[] = [];
  rows.forEach((row, index) => {
    const cells = (row.content ?? []).map((cell) => textOf(cell).replace(/\|/g, "\\|"));
    blocks.push({
      type: "table",
      content: `| ${cells.join(" | ")} |`,
      props: { row: index },
    });
    const isHeader = (row.content ?? []).some((cell) => cell.type === "tableHeader");
    if (isHeader && index === 0) {
      blocks.push({
        type: "table",
        content: `| ${cells.map(() => "---").join(" | ")} |`,
        props: { separator: true },
      });
    }
  });
  return blocks;
}

/** Tài liệu TipTap → chuỗi khối phẳng (khối con của khối gấp mở nằm trong `children`). */
export function docToBlocks(doc: JSONContent): DraftBlock[] {
  const blocks: DraftBlock[] = [];

  for (const node of doc.content ?? []) {
    switch (node.type) {
      case "heading": {
        const level = Number(node.attrs?.level ?? 1);
        blocks.push({
          type: "heading",
          content: `${"#".repeat(level)} ${inlineToMarkdown(node.content)}`,
          props: { level },
        });
        break;
      }
      case "bulletList":
      case "orderedList": {
        const type = node.type === "bulletList" ? "bulleted_list" : "numbered_list";
        (node.content ?? []).forEach((item, index) => {
          blocks.push({
            type,
            content: `- ${listItemText(item)}`,
            props: type === "numbered_list" ? { index: index + 1 } : {},
          });
        });
        break;
      }
      case "taskList": {
        (node.content ?? []).forEach((item) => {
          blocks.push({
            type: "todo",
            content: `- ${listItemText(item)}`,
            props: { checked: Boolean(item.attrs?.checked) },
          });
        });
        break;
      }
      case "blockquote": {
        blocks.push({
          type: "quote",
          content: (node.content ?? [])
            .map((child) => `> ${inlineToMarkdown(child.content)}`)
            .join("\n"),
          props: {},
        });
        break;
      }
      case "codeBlock": {
        blocks.push({
          type: "code",
          content: textOf(node),
          props: { language: (node.attrs?.language as string) || "plain" },
        });
        break;
      }
      case "mathBlock": {
        blocks.push({ type: "math", content: textOf(node), props: {} });
        break;
      }
      case "callout": {
        blocks.push({
          type: "callout",
          content: (node.content ?? [])
            .map((child) => inlineToMarkdown(child.content))
            .join("\n"),
          props: { level: (node.attrs?.level as string) ?? "note" },
        });
        break;
      }
      case "toggleBlock": {
        const [summary, ...rest] = node.content ?? [];
        blocks.push({
          type: "toggle",
          content: inlineToMarkdown(summary?.content),
          props: { collapsed: Boolean(node.attrs?.collapsed) },
          children: docToBlocks({ type: "doc", content: rest }),
        });
        break;
      }
      case "imageBlock": {
        const attachment = (node.attrs?.attachment as string) ?? "";
        if (!attachment) break;
        blocks.push({
          type: "image",
          content: `![${(node.attrs?.alt as string) ?? ""}](/api/attachments/${attachment})`,
          props: { attachment, alt: (node.attrs?.alt as string) ?? "" },
        });
        break;
      }
      case "horizontalRule": {
        blocks.push({ type: "divider", content: "---", props: {} });
        break;
      }
      case "table": {
        blocks.push(...tableBlocks(node));
        break;
      }
      default: {
        blocks.push({
          type: "paragraph",
          content: inlineToMarkdown(node.content),
          props: {},
        });
      }
    }
  }

  return blocks;
}

function stripPrefix(content: string, prefix: RegExp): string {
  return content.replace(prefix, "");
}

function paragraphOf(text: string): JSONContent {
  const content = parseInline(text);
  return content.length ? { type: "paragraph", content } : { type: "paragraph" };
}

function tableRowOf(content: string, header: boolean): JSONContent {
  const cells = content
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((cell) => cell.trim().replace(/\\\|/g, "|"));
  return {
    type: "tableRow",
    content: cells.map((cell) => ({
      type: header ? "tableHeader" : "tableCell",
      content: [paragraphOf(cell)],
    })),
  };
}

const SEPARATOR_ROW = /^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$/;

/** Chuỗi khối của máy chủ → tài liệu TipTap. */
export function blocksToDoc(blocks: ServerBlock[]): JSONContent {
  const roots = blocks.filter((block) => block.parent_block_id === null);
  const childrenOf = (id: number) => blocks.filter((block) => block.parent_block_id === id);
  const content: JSONContent[] = [];
  let index = 0;

  const groupList = (type: string, wrapper: string, itemType: string) => {
    const items: JSONContent[] = [];
    while (index < roots.length && roots[index].type === type) {
      const block = roots[index];
      const text = stripPrefix(block.content, /^-\s*/);
      items.push(
        itemType === "taskItem"
          ? {
              type: "taskItem",
              attrs: { checked: Boolean(block.props?.checked) },
              content: [paragraphOf(text)],
            }
          : { type: "listItem", content: [paragraphOf(text)] },
      );
      index += 1;
    }
    content.push({ type: wrapper, content: items });
  };

  while (index < roots.length) {
    const block = roots[index];
    switch (block.type) {
      case "heading": {
        const level = Number(block.props?.level ?? 1);
        content.push({
          type: "heading",
          attrs: { level },
          content: parseInline(stripPrefix(block.content, /^#{1,6}\s*/)),
        });
        index += 1;
        break;
      }
      case "bulleted_list":
        groupList("bulleted_list", "bulletList", "listItem");
        break;
      case "numbered_list":
        groupList("numbered_list", "orderedList", "listItem");
        break;
      case "todo":
        groupList("todo", "taskList", "taskItem");
        break;
      case "quote": {
        content.push({
          type: "blockquote",
          content: block.content
            .split("\n")
            .map((line) => paragraphOf(stripPrefix(line, /^>\s*/))),
        });
        index += 1;
        break;
      }
      case "code": {
        content.push({
          type: "codeBlock",
          attrs: { language: (block.props?.language as string) ?? null },
          ...(block.content ? { content: [{ type: "text", text: block.content }] } : {}),
        });
        index += 1;
        break;
      }
      case "math": {
        content.push({
          type: "mathBlock",
          ...(block.content ? { content: [{ type: "text", text: block.content }] } : {}),
        });
        index += 1;
        break;
      }
      case "callout": {
        content.push({
          type: "callout",
          attrs: { level: (block.props?.level as string) ?? "note" },
          content: block.content.split("\n").map(paragraphOf),
        });
        index += 1;
        break;
      }
      case "toggle": {
        content.push({
          type: "toggleBlock",
          attrs: { collapsed: Boolean(block.props?.collapsed) },
          content: [
            paragraphOf(block.content),
            ...(blocksToDoc(
              childrenOf(block.id).map((child) => ({ ...child, parent_block_id: null })),
            ).content ?? []),
          ],
        });
        index += 1;
        break;
      }
      case "image": {
        content.push({
          type: "imageBlock",
          attrs: {
            attachment: (block.props?.attachment as string) ?? null,
            alt: (block.props?.alt as string) ?? "",
          },
        });
        index += 1;
        break;
      }
      case "divider": {
        content.push({ type: "horizontalRule" });
        index += 1;
        break;
      }
      case "table": {
        const rows: JSONContent[] = [];
        let first = true;
        while (index < roots.length && roots[index].type === "table") {
          const row = roots[index].content.trim();
          index += 1;
          const inner = row.replace(/^\|/, "").replace(/\|$/, "");
          if (SEPARATOR_ROW.test(inner.trim())) continue;
          rows.push(tableRowOf(row, first));
          first = false;
        }
        if (rows.length) content.push({ type: "table", content: rows });
        break;
      }
      default: {
        content.push(paragraphOf(block.content));
        index += 1;
      }
    }
  }

  return { type: "doc", content: content.length ? content : [{ type: "paragraph" }] };
}
