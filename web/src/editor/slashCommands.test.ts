import { describe, expect, it } from "vitest";

import type { VietNotionEditor } from "./schema";
import { filterCommands, slashCommands } from "./slashCommands";

/**
 * Lệnh gạch chéo: nhãn tiếng Việt, tìm được bằng tiếng Việt (có dấu, không dấu) lẫn tên tiếng
 * Anh quen từ Notion, và mục khớp nhất luôn đứng đầu để Enter chọn đúng.
 */

// Chỉ `onItemClick` dùng tới khung soạn thảo; lọc thì không.
const commands = slashCommands({} as VietNotionEditor);
const top = (query: string) => filterCommands(query, commands)[0]?.id;

describe("lệnh gạch chéo — tìm bằng tiếng Việt và tiếng Anh", () => {
  it.each([
    // Tiếng Anh, đúng tên trong Notion.
    ["text", "paragraph"],
    ["heading 1", "heading-1"],
    ["heading 2", "heading-2"],
    ["heading 3", "heading-3"],
    ["h1", "heading-1"],
    ["h2", "heading-2"],
    ["bulleted list", "bullet-list"],
    ["bullet", "bullet-list"],
    ["numbered list", "ordered-list"],
    ["numbered", "ordered-list"],
    ["to-do list", "task-list"],
    ["todo", "task-list"],
    ["to do", "task-list"],
    ["checklist", "task-list"],
    ["toggle", "toggle"],
    ["toggle list", "toggle"],
    ["quote", "blockquote"],
    ["code", "code-block"],
    ["code block", "code-block"],
    ["equation", "math-block"],
    ["math", "math-block"],
    ["callout", "callout"],
    ["divider", "divider"],
    ["hr", "divider"],
    ["---", "divider"],
    ["table", "table"],
    ["image", "image"],
    ["img", "image"],
    ["photo", "image"],
    ["embed", "embed"],
    ["youtube", "embed"],
    ["whiteboard", "canvas"],
    ["mermaid", "diagram-mermaid"],
    ["flowchart", "diagram-mermaid"],
    ["handwriting", "handwriting"],
    // Tiếng Việt có dấu.
    ["Tiêu đề 1", "heading-1"],
    ["tiêu đề 2", "heading-2"],
    ["danh sách", "bullet-list"],
    ["danh sách có số", "ordered-list"],
    ["việc cần làm", "task-list"],
    ["trích dẫn", "blockquote"],
    ["khối mã", "code-block"],
    ["công thức", "math-block"],
    ["bảng", "table"],
    ["ảnh", "image"],
    ["hình ảnh", "image"],
    ["đường kẻ", "divider"],
    ["nhúng", "embed"],
    ["bảng vẽ", "canvas"],
    ["viết tay", "handwriting"],
    ["sơ đồ", "diagram-mermaid"],
    // Tiếng Việt không dấu.
    ["tieu de 3", "heading-3"],
    ["viec can lam", "task-list"],
    ["trich dan", "blockquote"],
    ["cong thuc", "math-block"],
    ["duong ke", "divider"],
    ["luu y", "callout"],
    // Gõ sót chữ.
    ["bulet", "bullet-list"],
    ["tbl", "table"],
    ["dividr", "divider"],
    ["calout", "callout"],
  ])("/%s → %s", (query, expected) => {
    expect(top(query)).toBe(expected);
  });

  it("gõ dở một chữ: mục đầu là mục hợp lý nhất", () => {
    expect(top("tieu")).toBe("heading-1");
    expect(top("head")).toBe("heading-1");
    expect(top("h")).toBe("heading-1");
    expect(top("num")).toBe("ordered-list");
    expect(top("div")).toBe("divider");
    expect(top("quo")).toBe("blockquote");
  });

  it("chữ 'list' ra cả ba kiểu danh sách", () => {
    const ids = filterCommands("list", commands).map((command) => command.id);
    expect(ids.slice(0, 3)).toEqual(expect.arrayContaining(["bullet-list", "ordered-list", "task-list"]));
  });

  it("nhãn hiện ra vẫn là tiếng Việt khi tìm bằng tiếng Anh", () => {
    expect(filterCommands("heading 1", commands)[0].title).toBe("Tiêu đề 1");
    expect(filterCommands("to-do list", commands)[0].title).toBe("Việc cần làm");
  });

  it("chưa gõ gì: đủ lệnh, giữ nhóm; đã gõ: danh sách phẳng theo điểm", () => {
    expect(filterCommands("", commands)).toHaveLength(commands.length);
    expect(filterCommands("", commands)[0].group).toBe("Văn bản");
    expect(filterCommands("bang", commands)[0].group).toBeUndefined();
  });

  it("không khớp gì thì rỗng (danh sách đóng), không bắt bừa", () => {
    expect(filterCommands("xyzw", commands)).toEqual([]);
    expect(filterCommands("hôm nay trời đẹp", commands)).toEqual([]);
  });
});
