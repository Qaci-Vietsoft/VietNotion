import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { DbColumn, DbRow, DbView, DbViewRows } from "../api";
import { CalendarView, GalleryView, TimelineView } from "./DbExtraViews";

afterEach(cleanup);

const columns: DbColumn[] = [
  { id: 1, name: "Bắt đầu", kind: "date", required: false },
  { id: 2, name: "Hạn", kind: "date", required: false },
  { id: 3, name: "Trạng thái", kind: "select", required: false },
];
const row = (id: number, title: string, cells: Record<string, unknown>): DbRow => ({ id, title, table: 9, trashed: false, cells });
const rows = [
  row(10, "Soạn đề cương", { "1": "2026-12-10", "2": "2026-12-14", "3": "Đang làm" }),
  row(11, "Nộp báo cáo", { "1": "2026-12-20" }),
  row(12, "Chưa xếp lịch", {}),
];
const data = { rows, count: 3, next_cursor: null, groups: null, visible_columns: columns } as unknown as DbViewRows;
const view = (kind: DbView["kind"], extra: Partial<DbView> = {}): DbView => ({
  id: 1, name: kind, kind, group_by: null, hidden_columns: [], column_order: [], filter: null, sorts: [], ...extra,
});

describe("dạng xem lịch / thư viện / dòng thời gian", () => {
  it("lịch đặt mỗi hàng đúng ô ngày, hàng không có ngày nằm dưới, bấm mở trang", () => {
    const onOpen = vi.fn();
    render(<CalendarView view={view("calendar", { date_column: 1 })} data={data} columns={columns} canEdit onOpen={onOpen} onPickDate={vi.fn()} onAdd={vi.fn()} />);
    // Lịch mở ở tháng hiện tại; chuyển về tháng 12/2026 bằng nút tháng trước/sau.
    const label = () => screen.getByText(/^Tháng \d+\/\d+$/).textContent!;
    for (let i = 0; i < 30 && label() !== "Tháng 12/2026"; i += 1) {
      fireEvent.click(screen.getByLabelText(label().endsWith("2026") || Number(label().split("/")[1]) < 2026 ? "Tháng sau" : "Tháng trước"));
    }
    expect(label()).toBe("Tháng 12/2026");
    const cell = (day: string) => document.querySelector(`[data-day="${day}"]`) as HTMLElement;
    expect(within(cell("2026-12-10")).getByText("Soạn đề cương")).toBeTruthy();
    expect(within(cell("2026-12-20")).getByText("Nộp báo cáo")).toBeTruthy();
    expect(within(cell("2026-12-11")).queryByText("Soạn đề cương")).toBeNull();
    expect(screen.getByText(/Chưa có ngày/).textContent).toContain("Chưa xếp lịch");
    fireEvent.click(within(cell("2026-12-10")).getByText("Soạn đề cương"));
    expect(onOpen).toHaveBeenCalledWith(10);
  });

  it("lịch chưa chọn cột ngày thì hỏi chọn, không vẽ lưới", () => {
    render(<CalendarView view={view("calendar", { date_column: null })} data={data} columns={columns} canEdit onOpen={vi.fn()} onPickDate={vi.fn()} onAdd={vi.fn()} />);
    expect(screen.getByRole("combobox")).toBeTruthy();
    expect(screen.queryByRole("grid")).toBeNull();
  });

  it("thư viện hiện thẻ có tên và tối đa ba giá trị có dữ liệu", () => {
    render(<GalleryView data={data} columns={columns} canEdit onOpen={vi.fn()} onAdd={vi.fn()} />);
    const card = screen.getByText("Soạn đề cương").closest("article")!;
    expect(card.textContent).toContain("Đang làm");
    expect(card.textContent).toContain("2026-12-14");
    expect(screen.getByText("＋ Thẻ mới")).toBeTruthy();
  });

  it("dòng thời gian: bar kéo từ ngày bắt đầu tới ngày kết thúc", () => {
    render(<TimelineView view={view("timeline", { date_column: 1, end_column: 2 })} data={data} columns={columns} canEdit onOpen={vi.fn()} onPickDate={vi.fn()} onPickEnd={vi.fn()} />);
    const bar = screen.getByTitle(/Soạn đề cương · 2026-12-10 → 2026-12-14/);
    expect((bar as HTMLElement).style.gridColumn).toBe("1 / span 5");
    expect(screen.getByTitle(/Nộp báo cáo/)).toBeTruthy();
    expect(screen.getByText(/Chưa có ngày bắt đầu/).textContent).toContain("Chưa xếp lịch");
  });
});
