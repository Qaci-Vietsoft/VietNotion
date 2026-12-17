import { expect, it } from "vitest";

import { mapThrough } from "./session";
import {
  applySplice,
  byteOffset,
  bodyText,
  diffSplice,
  indexOfByte,
  lineOf,
  mapIndex,
  markdownToPlain,
  merge3,
  plainToMarkdown,
  utf8Length,
} from "./text";

it("sửa nhỏ nhất chỉ chạm phần giữa", () => {
  const splice = diffSplice("Đoạn một", "Đoạn hai một")!;
  expect(applySplice("Đoạn một", splice)).toBe("Đoạn hai một");
  expect(splice.remove).toBe(0);
  expect(splice.insert.length).toBeLessThanOrEqual(4);
  expect(diffSplice("a", "a")).toBeNull();
});

it("không cắt đôi ký tự cặp thay thế (emoji)", () => {
  const splice = diffSplice("a😀b", "a😁b")!;
  expect(applySplice("a😀b", splice)).toBe("a😁b");
  expect(splice.insert).toBe("😁");
  expect(splice.remove).toBe(2);
});

it("byte UTF-8 và vị trí UTF-16 đổi qua lại đúng với tiếng Việt", () => {
  const text = "Đoạn một 😀 ươ";
  expect(utf8Length("Đ")).toBe(2);
  for (let i = 0; i <= text.length; i += 1) {
    if (i > 0 && text.charCodeAt(i - 1) >= 0xd800 && text.charCodeAt(i - 1) <= 0xdbff) continue;
    expect(indexOfByte(text, byteOffset(text, i))).toBe(i);
  }
  // Byte nằm giữa ký tự thì lùi về đầu ký tự.
  expect(indexOfByte("Đoạn", 1)).toBe(0);
});

it("chữ cả trang xếp theo (position, id) như máy chủ, không theo cây", () => {
  const blocks = [
    { id: 3, position: 1024, content: "c" },
    { id: 1, position: 1024, content: "a" },
    { id: 2, position: 512, content: "b" },
  ];
  expect(bodyText(blocks)).toBe("b\na\nc");
  expect(lineOf("ab\ncd", 4)).toEqual({ line: 1, column: 1 });
});

it("gộp 3 bên: hai sửa ở hai chỗ giữ cả hai, đè nhau thì không mất chữ", () => {
  expect(merge3("một hai ba", "MỘT hai ba", "một hai BA")).toBe("MỘT hai BA");
  expect(merge3("abc", "abc", "abX")).toBe("abX");
  expect(merge3("abc", "aYc", "aYc")).toBe("aYc");
  const clash = merge3("hello world", "hello brave world", "hello there");
  expect(clash).toContain("brave");
  expect(clash).toContain("there");
});

it("vị trí con trỏ dời theo thay đổi", () => {
  expect(mapIndex(5, { index: 2, remove: 0, insert: "xx" })).toBe(7);
  expect(mapIndex(1, { index: 2, remove: 0, insert: "xx" })).toBe(1);
  expect(mapThrough([{ retain: 2 }, { insert: "xx" }], 5)).toBe(7);
  expect(mapThrough([{ retain: 2 }, { delete: 2 }], 5)).toBe(3);
  expect(mapThrough([{ retain: 6 }, { insert: "z" }], 5)).toBe(5);
});

it("cột Markdown ↔ chữ hiển thị bỏ qua dấu **", () => {
  const rest = "Mục **đậm** thứ";
  expect(markdownToPlain(rest, 9)).toBe(7);
  expect(plainToMarkdown(rest, 7)).toBe(9);
  expect(plainToMarkdown(rest, 0)).toBe(0);
});
