import { describe, expect, it } from "vitest";

import { titleFromFirstLine } from "./pageSync";

const para = (text: string) => ({ content: text ? [{ type: "text", text, styles: {} }] : [], children: [] });

describe("titleFromFirstLine", () => {
  it("lấy dòng chữ đầu tiên, bỏ qua dòng trống", () => {
    expect(titleFromFirstLine([para(""), para("Đi chợ cuối tuần"), para("Rau, thịt")])).toBe("Đi chợ cuối tuần");
  });

  it("tìm trong khối con và liên kết", () => {
    const link = { content: [{ type: "link", href: "x", content: [{ type: "text", text: "Lịch họp", styles: {} }] }], children: [] };
    expect(titleFromFirstLine([{ content: [], children: [link] }])).toBe("Lịch họp");
  });

  it("cắt ở ranh giới từ khi quá dài", () => {
    const long = "Kế hoạch chuyến đi Đà Lạt cùng cả nhà vào dịp nghỉ Tết năm nay gồm những việc sau";
    const title = titleFromFirstLine([para(long)], 40) ?? "";
    expect(title.endsWith("…")).toBe(true);
    expect(title.length).toBeLessThanOrEqual(41);
    expect(long.startsWith(title.slice(0, -1))).toBe(true);
  });

  it("trang chưa có chữ thì không đặt tên", () => {
    expect(titleFromFirstLine([para(""), { content: undefined, children: [] }])).toBeNull();
  });
});
