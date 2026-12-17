import { expect, it } from "vitest";

import type { EditorBlock, ServerBlock } from "../editor/serialize";
import { pair, sameStructure } from "./bridge";

const server = (id: number, type: string, content: string, position = id * 1024, props = {}): ServerBlock => ({
  id,
  type,
  content,
  props,
  parent_block_id: null,
  position,
});

const saved = [server(1, "heading", "# Tiêu đề", 1024, { level: 1 }), server(2, "paragraph", "Đoạn một"), server(3, "paragraph", "Đoạn hai")];

const doc = (...blocks: EditorBlock[]): EditorBlock[] => blocks;
const text = (id: string, content: string): EditorBlock => ({ id, type: "paragraph", content: [{ type: "text", text: content, styles: {} } as never] });

it("chỉ sửa chữ: cấu trúc vẫn khớp và chữ khung soạn thảo thay chữ đã lưu", () => {
  const document = doc(
    { id: "1", type: "heading", props: { level: 1 }, content: [{ type: "text", text: "Tiêu đề", styles: {} } as never] },
    text("2", "Đoạn một nữa"),
    text("3", "Đoạn hai"),
  );
  expect(sameStructure(document, saved, new Map())).toBe(true);
  const pairing = pair(document, saved, new Map());
  expect(pairing.contents).toEqual(["# Tiêu đề", "Đoạn một nữa", "Đoạn hai"]);
});

it("khối mới gõ (chưa có mã máy chủ) không ghép được và làm cấu trúc lệch", () => {
  const document = doc(
    { id: "1", type: "heading", props: { level: 1 }, content: [{ type: "text", text: "Tiêu đề", styles: {} } as never] },
    text("2", "Đoạn một"),
    text("zz-moi", "mới tinh"),
    text("3", "Đoạn hai"),
  );
  expect(sameStructure(document, saved, new Map())).toBe(false);
  const pairing = pair(document, saved, new Map());
  expect(pairing.matched.size).toBe(3);
  // Sau lần lưu đầu, id ngẫu nhiên đã có id máy chủ: ghép được.
  const known = new Map([["zz-moi", 9]]);
  expect(pair(document, [...saved, server(9, "paragraph", "", 2500)], known).matched.size).toBe(4);
});

it("đổi kiểu khối chờ lưu thì khối đó không ghép (đi đường lưu cũ)", () => {
  const document = doc(
    { id: "1", type: "heading", props: { level: 2 }, content: [{ type: "text", text: "Tiêu đề", styles: {} } as never] },
    text("2", "Đoạn một"),
    text("3", "Đoạn hai"),
  );
  expect(pair(document, saved, new Map()).matched.has(1)).toBe(false);
});
