import { describe, expect, it, vi } from "vitest";

import { mentionItems, pageHref, type MentionSource } from "./mentionItems";

/** Gõ `@`: nhắc tên (kèm thông báo) và liên kết trang, gõ không dấu cũng khớp. */

const inserted: unknown[][] = [];
const editor = { insertInlineContent: (content: unknown[]) => inserted.push(content) } as never;

function source(extra: Partial<MentionSource> = {}): MentionSource {
  return {
    people: async (q) => [{ id: 2, name: "dev:Bình" }, { id: 3, name: "dev:Chi" }].filter((p) => p.name.toLowerCase().includes(q.toLowerCase()) || q === ""),
    pages: [
      { id: 1, title: "Trang đang soạn" },
      { id: 5, title: "Quy trình nghỉ phép" },
      { id: 6, title: "Kế hoạch quý 4" },
    ],
    current: 1,
    onMention: vi.fn(),
    onLink: vi.fn(),
    ...extra,
  };
}

describe("gợi ý khi gõ @", () => {
  it("liệt kê người rồi trang, nhóm tách rõ, không gợi ý chính trang đang soạn", async () => {
    const items = await mentionItems(editor, source(), "");
    expect(items.map((i) => [i.group, i.title])).toEqual([
      ["Nhắc tên", "Bình"],
      ["Nhắc tên", "Chi"],
      ["Liên kết trang", "Quy trình nghỉ phép"],
      ["Liên kết trang", "Kế hoạch quý 4"],
    ]);
  });

  it("gõ không dấu vẫn ra trang có dấu", async () => {
    const items = await mentionItems(editor, source(), "nghi phep");
    expect(items.map((i) => i.title)).toEqual(["Quy trình nghỉ phép"]);
  });

  it("chọn người: chèn @Tên in đậm và báo máy chủ để tạo thông báo", async () => {
    inserted.length = 0;
    const s = source();
    const [binh] = await mentionItems(editor, s, "");
    binh.onItemClick();
    expect(inserted[0][0]).toEqual({ type: "text", text: "@Bình", styles: { bold: true } });
    expect(s.onMention).toHaveBeenCalledWith(2);
  });

  it("chọn trang: chèn liên kết tới trang và tạo liên kết ngược", async () => {
    inserted.length = 0;
    const s = source();
    const items = await mentionItems(editor, s, "quy trinh");
    items[0].onItemClick();
    expect(inserted[0][0]).toEqual({ type: "link", href: pageHref(5), content: "Quy trình nghỉ phép" });
    expect(s.onLink).toHaveBeenCalledWith(5);
  });

  it("chưa ai xem được trang: có dòng giải thích ở mục Nhắc tên (chỉ khi chưa gõ gì)", async () => {
    const none = source({ people: async () => [] });
    const empty = await mentionItems(editor, none, "");
    expect(empty[0]).toMatchObject({ group: "Nhắc tên", title: "Chưa có ai khác xem được trang này" });
    // Đang gõ tên thì không chèn dòng này làm rối kết quả.
    const typed = await mentionItems(editor, none, "ke hoach");
    expect(typed.every((i) => i.group === "Liên kết trang")).toBe(true);
    // Bấm vào dòng giải thích không chèn gì.
    inserted.length = 0;
    empty[0].onItemClick();
    expect(inserted).toHaveLength(0);
  });

  it("máy chủ lỗi khi tìm người thì vẫn gợi ý được trang", async () => {
    const items = await mentionItems(editor, source({ people: () => Promise.reject(new Error("mạng")) }), "ke hoach");
    expect(items.map((i) => i.title)).toEqual(["Kế hoạch quý 4"]);
  });
});
