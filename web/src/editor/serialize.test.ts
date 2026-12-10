/** Chuỗi khối của máy chủ phải đi và về mà không mất kiểu khối nào của đợt MVP. */
import { expect, it } from "vitest";

import { blocksToDoc, docToBlocks, type ServerBlock } from "./serialize";

function asServerBlocks(drafts: ReturnType<typeof docToBlocks>): ServerBlock[] {
  const rows: ServerBlock[] = [];
  let id = 1;
  const emit = (draft: (typeof drafts)[number], parent: number | null) => {
    const mine = id++;
    rows.push({
      id: mine,
      type: draft.type,
      content: draft.content,
      props: draft.props,
      parent_block_id: parent,
      position: rows.length,
    });
    for (const child of draft.children ?? []) emit(child, mine);
  };
  for (const draft of drafts) emit(draft, null);
  return rows;
}

const doc = {
  type: "doc",
  content: [
    { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "Tiêu đề" }] },
    {
      type: "paragraph",
      content: [
        { type: "text", text: "chữ " },
        { type: "text", text: "đậm", marks: [{ type: "bold" }] },
      ],
    },
    {
      type: "bulletList",
      content: [{ type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "mục" }] }] }],
    },
    {
      type: "orderedList",
      content: [{ type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "một" }] }] }],
    },
    {
      type: "taskList",
      content: [
        {
          type: "taskItem",
          attrs: { checked: true },
          content: [{ type: "paragraph", content: [{ type: "text", text: "đã xong" }] }],
        },
      ],
    },
    { type: "blockquote", content: [{ type: "paragraph", content: [{ type: "text", text: "trích" }] }] },
    { type: "codeBlock", attrs: { language: "rust" }, content: [{ type: "text", text: "fn main() {}" }] },
    { type: "mathBlock", content: [{ type: "text", text: "a^2 + b^2" }] },
    {
      type: "callout",
      attrs: { level: "warning" },
      content: [{ type: "paragraph", content: [{ type: "text", text: "cẩn thận" }] }],
    },
    {
      type: "toggleBlock",
      attrs: { collapsed: false },
      content: [
        { type: "paragraph", content: [{ type: "text", text: "mở ra" }] },
        { type: "paragraph", content: [{ type: "text", text: "bên trong" }] },
      ],
    },
    { type: "imageBlock", attrs: { attachment: "abc", alt: "ảnh" } },
    { type: "horizontalRule" },
    {
      type: "table",
      content: [
        {
          type: "tableRow",
          content: [
            { type: "tableHeader", content: [{ type: "paragraph", content: [{ type: "text", text: "Tên" }] }] },
            { type: "tableHeader", content: [{ type: "paragraph", content: [{ type: "text", text: "Số" }] }] },
          ],
        },
        {
          type: "tableRow",
          content: [
            { type: "tableCell", content: [{ type: "paragraph", content: [{ type: "text", text: "Trang" }] }] },
            { type: "tableCell", content: [{ type: "paragraph", content: [{ type: "text", text: "12" }] }] },
          ],
        },
      ],
    },
  ],
};

it("moi_kieu_khoi_mvp_di_va_ve_khong_doi", () => {
  const drafts = docToBlocks(doc);
  expect(drafts.map((d) => d.type)).toEqual([
    "heading",
    "paragraph",
    "bulleted_list",
    "numbered_list",
    "todo",
    "quote",
    "code",
    "math",
    "callout",
    "toggle",
    "image",
    "divider",
    "table",
    "table",
    "table",
  ]);

  const again = blocksToDoc(asServerBlocks(drafts));
  expect((again.content ?? []).map((node) => node.type)).toEqual([
    "heading",
    "paragraph",
    "bulletList",
    "orderedList",
    "taskList",
    "blockquote",
    "codeBlock",
    "mathBlock",
    "callout",
    "toggleBlock",
    "imageBlock",
    "horizontalRule",
    "table",
  ]);
  // Hai vòng liên tiếp phải đứng yên: không thêm, không bớt, không đổi chữ.
  expect(docToBlocks(again)).toEqual(drafts);
});

it("noi_dung_khoi_la_mot_dong_markdown_may_chu_doc_duoc", () => {
  const drafts = docToBlocks(doc);
  expect(drafts[0].content).toBe("## Tiêu đề");
  expect(drafts[1].content).toBe("chữ **đậm**");
  expect(drafts[2].content).toBe("- mục");
  expect(drafts[6].props.language).toBe("rust");
  expect(drafts[8].props.level).toBe("warning");
  expect(drafts[9].children?.map((child) => child.content)).toEqual(["bên trong"]);
  expect(drafts[12].content).toBe("| Tên | Số |");
  expect(drafts[13].content).toBe("| --- | --- |");
});
