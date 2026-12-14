import { expect, it } from "vitest";

import { frameSource, isInteractive, parseWebUrl } from "./EmbedBlock";
import { blocksToDoc, docToBlocks, type ServerBlock } from "./serialize";

/** Khối nhúng và chú thích viết tay: cách đọc địa chỉ và cách lưu qua lại với máy chủ. */

it("chi_nguon_trong_danh_sach_moi_co_khung_va_chi_http", () => {
  expect(isInteractive(parseWebUrl("https://www.youtube.com/watch?v=abc")!)).toBe(true);
  expect(isInteractive(parseWebUrl("https://notyoutube.com/x")!)).toBe(false);
  expect(isInteractive(parseWebUrl("https://example.com")!)).toBe(false);
  expect(parseWebUrl("javascript:alert(1)")).toBeNull();
  expect(parseWebUrl("khong phai dia chi")).toBeNull();
});

it("dia_chi_xem_doi_thanh_dia_chi_nhung", () => {
  const src = (raw: string) => frameSource(parseWebUrl(raw)!);
  expect(src("https://www.youtube.com/watch?v=abc&t=3")).toBe("https://www.youtube-nocookie.com/embed/abc");
  expect(src("https://youtu.be/abc")).toBe("https://www.youtube-nocookie.com/embed/abc");
  expect(src("https://vimeo.com/123")).toBe("https://player.vimeo.com/video/123");
  expect(src("https://docs.google.com/document/d/X/edit?usp=sharing")).toBe("https://docs.google.com/document/d/X/preview");
});

const server = (overrides: Partial<ServerBlock>): ServerBlock => ({
  id: 1,
  type: "paragraph",
  content: "",
  props: {},
  parent_block_id: null,
  position: 1,
  ...overrides,
});

it("khoi_nhung_luu_va_doc_lai_duoc_khoi_trong_thi_khong_luu", () => {
  const doc = blocksToDoc([
    server({ id: 4, type: "embed", content: "Video hướng dẫn", props: { url: "https://youtu.be/abc", interactive: true } }),
  ]);
  expect(doc[0]).toMatchObject({ type: "embed", props: { url: "https://youtu.be/abc", title: "Video hướng dẫn" } });
  const back = docToBlocks(doc);
  expect(back).toEqual([
    expect.objectContaining({ type: "embed", content: "Video hướng dẫn", props: { url: "https://youtu.be/abc", title: "Video hướng dẫn" } }),
  ]);
  // Máy khách không gửi `interactive`: máy chủ tự quyết.
  expect(back[0].props).not.toHaveProperty("interactive");
  expect(docToBlocks([{ type: "embed", props: { url: "", title: "" }, content: undefined, children: [] }])).toEqual([]);
});

it("khung_viet_tay_co_chu_thich_thi_noi_dung_la_chu_thich", () => {
  const doc = blocksToDoc([
    server({ type: "handwriting", content: "x", props: { strokes: [], caption: "Sơ đồ luồng duyệt nghỉ phép" } }),
  ]);
  const back = docToBlocks(doc);
  expect(back[0]).toMatchObject({ type: "handwriting", content: "Sơ đồ luồng duyệt nghỉ phép", props: { caption: "Sơ đồ luồng duyệt nghỉ phép" } });
  const bare = docToBlocks(blocksToDoc([server({ type: "handwriting", props: { strokes: [] } })]));
  expect(bare[0].content).toBe("Ghi chép viết tay (0 nét)");
});
