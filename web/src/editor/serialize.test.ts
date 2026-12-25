/** Chuỗi khối của máy chủ phải đi và về mà không mất kiểu khối nào của đợt MVP. */
import { expect, it } from "vitest";

import { blocksToDoc, docToBlocks, editorBlockId, type EditorBlock, type ServerBlock } from "./serialize";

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

const text = (value: string, styles: Record<string, true> = {}) => [
  { type: "text", text: value, styles },
];

const cell = (value: string) => ({
  type: "tableCell",
  content: text(value),
  props: {},
});

/** Một tài liệu BlockNote chứa đúng một khối mỗi kiểu của đợt MVP. */
const document_: EditorBlock[] = [
  { type: "heading", props: { level: 2 }, content: text("Tiêu đề") },
  {
    type: "paragraph",
    content: [
      { type: "text", text: "chữ ", styles: {} },
      { type: "text", text: "đậm", styles: { bold: true } },
    ],
  },
  { type: "bulletListItem", content: text("mục") },
  { type: "numberedListItem", content: text("một") },
  { type: "checkListItem", props: { checked: true }, content: text("đã xong") },
  { type: "quote", content: text("trích") },
  { type: "codeBlock", props: { language: "rust" }, content: text("fn main() {}") },
  { type: "math", content: text("a^2 + b^2") },
  { type: "callout", props: { level: "warning" }, content: text("cẩn thận") },
  {
    // Khối gấp mở là khối duy nhất của đợt MVP mang khối con.
    type: "toggleListItem",
    content: text("mở ra"),
    children: [{ type: "paragraph", content: text("bên trong") }],
  },
  { type: "image", props: { url: "/api/attachments/abc", caption: "ảnh" } },
  { type: "divider" },
  {
    type: "table",
    content: {
      type: "tableContent",
      headerRows: 1,
      rows: [
        { cells: [cell("Tên"), cell("Số")] },
        { cells: [cell("Trang"), cell("12")] },
      ],
    } as unknown as EditorBlock["content"],
  },
];

it("moi_kieu_khoi_mvp_di_va_ve_khong_doi", () => {
  const drafts = docToBlocks(document_);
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
  expect(again.map((block) => block.type)).toEqual([
    "heading",
    "paragraph",
    "bulletListItem",
    "numberedListItem",
    "checkListItem",
    "quote",
    "codeBlock",
    "math",
    "callout",
    "toggleListItem",
    "image",
    "divider",
    "table",
  ]);

  // Khối con của khối gấp mở phải về đúng chỗ, không trôi lên thành khối ngoài cùng.
  expect(again[9].children?.map((child) => child.type)).toEqual(["paragraph"]);

  // Hai vòng liên tiếp phải đứng yên: không thêm, không bớt, không đổi chữ. `local_id` là danh
  // tính khối (id máy chủ đi theo khối), không phải nội dung, nên so riêng ở dưới.
  const content = (list: ReturnType<typeof docToBlocks>): unknown =>
    list.map(({ local_id: _identity, children, ...rest }) =>
      children ? { ...rest, children: content(children) } : rest,
    );
  expect(content(docToBlocks(again))).toEqual(drafts);

  // Danh tính: khối nạp từ máy chủ mang id máy chủ, nên lần lưu sau nhận ra đúng khối đó dù có
  // khối mới chèn lên phía trên. Bảng mang id của hàng đầu.
  const server = asServerBlocks(drafts);
  const identified = docToBlocks(blocksToDoc(server));
  expect(identified[0].local_id).toBe(String(server[0].id));
  const firstRow = server.find((block) => block.type === "table")!;
  expect(identified.find((draft) => draft.type === "table")!.local_id).toBe(String(firstRow.id));
});

it("noi_dung_khoi_la_mot_dong_markdown_may_chu_doc_duoc", () => {
  const drafts = docToBlocks(document_);
  expect(drafts[0].content).toBe("## Tiêu đề");
  expect(drafts[1].content).toBe("chữ **đậm**");
  expect(drafts[2].content).toBe("- mục");
  expect(drafts[4].props.checked).toBe(true);
  expect(drafts[5].content).toBe("> trích");
  expect(drafts[6].props.language).toBe("rust");
  expect(drafts[7].content).toBe("a^2 + b^2");
  expect(drafts[8].props.level).toBe("warning");
  expect(drafts[9].children?.map((child) => child.content)).toEqual(["bên trong"]);
  expect(drafts[10].content).toBe("![ảnh](/api/attachments/abc)");
  expect(drafts[10].props.attachment).toBe("abc");
  expect(drafts[11].content).toBe("---");
  expect(drafts[12].content).toBe("| Tên | Số |");
  expect(drafts[13].content).toBe("| --- | --- |");
  expect(drafts[14].content).toBe("| Trang | 12 |");
});

it("khung viết tay: chú thích thành chữ để tìm kiếm, và về lại đúng chú thích", () => {
  const strokes = JSON.stringify([{ tool: "pen", color: "#000", width: 2.5, points: [[1, 1], [2, 2]] }]);
  const drafts = docToBlocks([
    { type: "handwriting", props: { strokes, caption: "  Sơ đồ luồng duyệt nghỉ phép " }, children: [] },
    { type: "handwriting", props: { strokes, caption: "" }, children: [] },
  ] as unknown as EditorBlock[]);
  expect(drafts[0].content).toBe("Sơ đồ luồng duyệt nghỉ phép");
  // Không có chú thích thì rơi về câu mô tả cũ, không để trống.
  expect(drafts[1].content).toBe("Ghi chép viết tay (1 nét)");
  const back = blocksToDoc(asServerBlocks(drafts));
  expect((back[0].props as { caption: string }).caption).toBe("Sơ đồ luồng duyệt nghỉ phép");
  expect((back[1].props as { caption: string }).caption).toBe("");
});

it("bảng vẽ tự do: đi và về giữ phần tử, bản xem trước, chú thích và chiều cao; chữ tìm kiếm là chú thích", () => {
  const scene = [{ type: "freedraw", id: "n1", x: 1, y: 2, width: 3, height: 4, points: [[0, 0], [1, 1]] }, { type: "text", id: "t1", text: "ghi chú" }];
  const doc = [
    { type: "canvas", props: { scene: JSON.stringify(scene), preview: "<svg xmlns='x'></svg>", caption: "  Sơ đồ nghỉ phép ", height: 360 }, children: [] },
    { type: "canvas", props: { scene: "[]", preview: "", caption: "" }, children: [] },
  ] as unknown as EditorBlock[];
  const drafts = docToBlocks(doc);
  expect(drafts[0].content).toBe("Sơ đồ nghỉ phép");
  expect(drafts[1].content).toBe("Bảng vẽ tự do (0 đối tượng)");
  expect((drafts[0].props as { scene: unknown[]; height: number }).scene).toHaveLength(2);
  expect((drafts[0].props as { height: number }).height).toBe(360);
  const back = blocksToDoc(asServerBlocks(drafts));
  const props = back[0].props as { scene: string; preview: string; caption: string; height: number };
  expect(JSON.parse(props.scene)).toEqual(scene);
  expect(props.preview).toBe("<svg xmlns='x'></svg>");
  expect(props.caption).toBe("Sơ đồ nghỉ phép");
  expect(props.height).toBe(360);
});

it("chiều cao khung viết tay và khung nhúng đi và về; giá trị hỏng thì bỏ", () => {
  const doc = [
    { type: "handwriting", props: { strokes: "[]", caption: "", height: 480 }, children: [] },
    { type: "embed", props: { url: "https://example.com", title: "", height: 520 }, children: [] },
    { type: "handwriting", props: { strokes: "[]", caption: "", height: "cao" }, children: [] },
  ] as unknown as EditorBlock[];
  const drafts = docToBlocks(doc);
  expect((drafts[0].props as { height: number }).height).toBe(480);
  expect((drafts[1].props as { height: number }).height).toBe(520);
  expect("height" in (drafts[2].props as object)).toBe(false);
  const back = blocksToDoc(asServerBlocks(drafts));
  expect((back[0].props as { height: number }).height).toBe(480);
  expect((back[1].props as { height: number }).height).toBe(520);
});

it("đoạn nằm trong hàng bảng quy về khối bảng ở trình soạn thảo (mã của hàng đầu)", () => {
  const row = (id: number, position: number, type = "table"): ServerBlock => ({ id, type, content: "| a | b |", props: {}, parent_block_id: null, position });
  const blocks = [row(1, 1, "paragraph"), row(2, 2), row(3, 3), row(4, 4), row(5, 5, "paragraph"), row(6, 6)];
  expect(editorBlockId(blocks, 4)).toBe(2);
  expect(editorBlockId(blocks, 2)).toBe(2);
  // Khối thường giữ nguyên, kể cả khi đứng cạnh bảng; hàng bảng của một bảng khác quy về hàng đầu của chính nó.
  expect(editorBlockId(blocks, 1)).toBe(1);
  expect(editorBlockId(blocks, 5)).toBe(5);
  expect(editorBlockId(blocks, 6)).toBe(6);
  expect(editorBlockId(blocks, 999)).toBe(999);
});

/** VN_03: gạch chân, gạch ngang (và màu) mất sau khi tải lại trang vì bộ chuyển đổi bỏ qua. */
it("gach_chan_gach_ngang_va_mau_chu_di_va_ve_khong_mat", () => {
  const text = (value: string, styles: Record<string, string | true> = {}) => ({ type: "text", text: value, styles });
  const doc: EditorBlock[] = [
    {
      id: "a",
      type: "paragraph",
      content: [
        text("Chữ "),
        text("gạch chân", { underline: true }),
        text(", "),
        text("gạch ngang", { strike: true }),
        text(", "),
        text("đỏ", { textColor: "red" }),
        text(", "),
        text("nền vàng đậm", { backgroundColor: "yellow", bold: true }),
        text(", "),
        text("đủ cả", { underline: true, strike: true, italic: true, textColor: "blue" }),
        text(" và "),
        text("mã", { code: true, strike: true }),
      ],
    },
    { id: "b", type: "heading", props: { level: 2 }, content: [text("Tiêu đề "), text("gạch", { underline: true })] },
  ];
  const drafts = docToBlocks(doc);
  expect(drafts[0].content).toBe(
    'Chữ <u>gạch chân</u>, ~~gạch ngang~~, <span data-text-color="red">đỏ</span>, ' +
      '<span data-background-color="yellow">**nền vàng đậm**</span>, ' +
      '<span data-text-color="blue"><u>~~*đủ cả*~~</u></span> và ~~`mã`~~',
  );
  expect(drafts[1].content).toBe("## Tiêu đề <u>gạch</u>");

  const server: ServerBlock[] = drafts.map((draft, index) => ({
    id: index + 1,
    type: draft.type,
    content: draft.content,
    props: draft.props,
    parent_block_id: null,
    position: index,
  }));
  const back = blocksToDoc(server);
  expect(back[0].content).toEqual(doc[0].content);
  expect(back[1].content).toEqual(doc[1].content);
});

it("noi_dung_cu_chi_co_dam_nghieng_ma_van_doc_nhu_truoc", () => {
  const back = blocksToDoc([
    { id: 1, type: "paragraph", content: "a **b** *c* `d` e", props: {}, parent_block_id: null, position: 0 },
  ]);
  expect(back[0].content).toEqual([
    { type: "text", text: "a ", styles: {} },
    { type: "text", text: "b", styles: { bold: true } },
    { type: "text", text: " ", styles: {} },
    { type: "text", text: "c", styles: { italic: true } },
    { type: "text", text: " ", styles: {} },
    { type: "text", text: "d", styles: { code: true } },
    { type: "text", text: " e", styles: {} },
  ]);
});
