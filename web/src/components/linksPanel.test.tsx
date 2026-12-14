import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { LinksPanel } from "./LinksPanel";

/**
 * Lỗi đã gặp khi kiểm từng nút: ô "Lọc theo tên trang" so khớp có phân biệt dấu, nên gõ
 * "quy trinh" không ra "Quy trình nghỉ phép" — trong khi ô tìm kiếm chính của app hứa "gõ không
 * dấu cũng được". Bài kiểm giữ lời hứa đó cho cả ô chọn liên kết.
 */

const outgoingLinks = vi.hoisted(() => vi.fn());
const backlinks = vi.hoisted(() => vi.fn());

vi.mock("../api", () => ({ api: { outgoingLinks, backlinks, createLink: vi.fn() } }));

const PAGES = [
  { id: 1, title: "Bắt đầu ở đây" },
  { id: 10, title: "Quy trình nghỉ phép" },
  { id: 11, title: "Quy trình xin thiết bị" },
  { id: 12, title: "Thang lương (hạn chế)" },
  { id: 13, title: "Đồ án nhóm" },
  { id: 14, title: "Mẫu: Báo cáo tuần" },
];

function shown(): string[] {
  return Array.from(document.querySelectorAll("dialog .vn-pick-search ~ * button, dialog li button"))
    .map((b) => b.textContent ?? "")
    .filter((t) => t.trim() !== "");
}

describe("Ô chọn trang để liên kết", () => {
  beforeEach(() => {
    outgoingLinks.mockResolvedValue([]);
    backlinks.mockResolvedValue([]);
  });

  it.each([
    ["quy trinh", ["Quy trình nghỉ phép", "Quy trình xin thiết bị"]],
    ["Quy trình", ["Quy trình nghỉ phép", "Quy trình xin thiết bị"]],
    ["thang luong", ["Thang lương (hạn chế)"]],
    ["do an", ["Đồ án nhóm"]],
    // Dấu hai chấm chen giữa: so chuỗi con trượt, so theo từng từ thì khớp.
    ["mau bao cao", ["Mẫu: Báo cáo tuần"]],
    ["bao cao", ["Mẫu: Báo cáo tuần"]],
  ])("loc_khong_dau: %s", async (query, expected) => {
    render(<LinksPanel page={1} pages={PAGES} onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("button", { name: "Liên kết tới trang…" }));
    fireEvent.change(screen.getByPlaceholderText("Lọc theo tên trang"), {
      target: { value: query },
    });
    for (const title of expected) {
      expect(shown().some((text) => text.includes(title))).toBe(true);
    }
    expect(shown().filter((text) => text.includes("Bắt đầu"))).toHaveLength(0);
  });

  it("nguoi_chi_xem_khong_thay_nut_them_lien_ket", async () => {
    render(<LinksPanel page={1} pages={PAGES} onOpen={() => {}} canEdit={false} />);
    await screen.findByText("Liên kết");
    expect(screen.queryByRole("button", { name: "Liên kết tới trang…" })).toBeNull();
  });
});
