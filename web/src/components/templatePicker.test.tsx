import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { TemplateSummary } from "../api";
import { TemplatePicker } from "./TemplatePicker";

let list: TemplateSummary[] = [
  { id: 1, title: "🎯 OKR quý", description: "Mục tiêu", category: "Công việc" },
  { id: 2, title: "📚 Ôn thi", description: "Lịch ôn", category: "Học tập" },
  { id: 3, title: "Mẫu riêng", description: "", category: null },
];
let added = 0;
const imported: string[] = [];

vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    templates: () => Promise.resolve(list),
    addStarterTemplates: () => {
      added += 1;
      list = [...list, { id: 4, title: "🧾 Hoá đơn", description: "", category: "Làm tự do" }];
      return Promise.resolve({ added: 1, total: 4 });
    },
    importNotionTemplate: (_workspace: number, url: string) => {
      imported.push(url);
      list = [...list, { id: 9, title: "📋 Họp 1-1", description: "", category: "Từ Notion" }];
      return Promise.resolve({ template: 9, title: "Họp 1-1", pages: 1, databases: 1, skipped: ["Khối \"button\" chưa hỗ trợ"] });
    },
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

afterEach(cleanup);

describe("TemplatePicker", () => {
  it("lọc theo nhóm và tìm không dấu", async () => {
    render(<TemplatePicker workspace={1} onClose={() => {}} onCreated={() => {}} />);
    // Mở ra là "Tất cả"; chọn nhóm thì chỉ còn mẫu của nhóm đó.
    await screen.findByText(/Ôn thi/);
    expect(screen.getByText(/OKR quý/)).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: /Học tập/, hidden: true }));
    expect(screen.queryByText(/OKR quý/)).toBeNull();
    fireEvent.click(screen.getByRole("tab", { name: /Tất cả/, hidden: true }));
    expect(screen.getByText(/OKR quý/)).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: /Của tôi/, hidden: true }));
    expect(screen.getByText(/Mẫu riêng/)).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: /Tất cả/, hidden: true }));
    fireEvent.change(screen.getByLabelText("Tìm mẫu"), { target: { value: "on thi" } });
    expect(screen.queryByText(/OKR quý/)).toBeNull();
    expect(screen.getByText(/Ôn thi/)).toBeTruthy();
  });

  it("thêm mẫu có sẵn rồi tải lại danh sách", async () => {
    render(<TemplatePicker workspace={1} onClose={() => {}} onCreated={() => {}} />);
    await screen.findByText(/Ôn thi/);
    fireEvent.click(screen.getByRole("tab", { name: /Tất cả/, hidden: true }));
    fireEvent.click(screen.getByRole("button", { name: /Thêm các mẫu có sẵn/, hidden: true }));
    await waitFor(() => expect(screen.getByText(/Hoá đơn/)).toBeTruthy());
    expect(added).toBe(1);
    expect(screen.getByRole("status", { hidden: true }).textContent).toMatch(/Đã thêm 1 mẫu/);
  });

  it("nhap_mau_notion_bang_link_roi_mo_nhom_tu_notion", async () => {
    render(<TemplatePicker workspace={1} onClose={() => {}} onCreated={() => {}} />);
    await screen.findByText(/Ôn thi/);
    fireEvent.click(screen.getByRole("tab", { name: /Tất cả/, hidden: true }));
    fireEvent.change(screen.getByLabelText("Nhập mẫu từ Notion", { selector: "input" }), {
      target: { value: "https://www.notion.com/templates/1-1-meeting-agenda" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Nhập", hidden: true }));
    await waitFor(() => expect(imported).toEqual(["https://www.notion.com/templates/1-1-meeting-agenda"]));
    expect(await screen.findByText(/Đã nhập “Họp 1-1” \(1 trang, 1 bảng dữ liệu\)/)).toBeTruthy();
    expect(screen.getByText("1 phần chưa chuyển được")).toBeTruthy();
    // Chuyển sang nhóm "Từ Notion": chỉ còn mẫu vừa nhập.
    await waitFor(() => expect(screen.queryByText(/OKR quý/)).toBeNull());
    expect(screen.getByText("Họp 1-1")).toBeTruthy();
  });
});
