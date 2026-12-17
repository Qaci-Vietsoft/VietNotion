import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { DbTable, DbView, DbViewRows } from "../api";
import { DatabaseView } from "./DatabaseView";

/** Cột Người (T05): chọn thành viên, avatar, "Của tôi", kanban nhóm theo người. */

const api = vi.hoisted(() => ({
  database: vi.fn(),
  viewRows: vi.fn(),
  updateRow: vi.fn(),
  addRow: vi.fn(),
  createView: vi.fn(),
  updateView: vi.fn(),
  addColumn: vi.fn(),
  members: vi.fn(),
  me: vi.fn(),
}));
vi.mock("../api", () => ({ api, ApiError: class extends Error {} }));

afterEach(cleanup);

const TABLE_VIEW: DbView = { id: 1, name: "Bảng", kind: "table", group_by: null, hidden_columns: [], column_order: [], filter: null, sorts: [] };
const KANBAN_VIEW: DbView = { ...TABLE_VIEW, id: 2, name: "Kanban", kind: "kanban", group_by: 1 };
const COLUMNS = [{ id: 1, name: "Phụ trách", kind: "person" as const, required: false }];
const MEMBERS = [
  { id: 10, subject: "dev:an", role: "admin" as const },
  { id: 11, subject: "dev:bình", role: "member" as const },
];
const ROWS = [
  { id: 29, title: "Viết đặc tả", table: 28, trashed: false, cells: { "1": [10, 11] } },
  { id: 30, title: "Rà soát", table: 28, trashed: false, cells: {} },
];

function rows(view: DbView, extra: Partial<DbViewRows> = {}): DbViewRows {
  return { view, visible_columns: COLUMNS, count: 2, rows: ROWS, next_cursor: null, groups: null, ...extra };
}

describe("Cột Người", () => {
  let views: DbView[];
  beforeEach(() => {
    vi.clearAllMocks();
    views = [TABLE_VIEW, KANBAN_VIEW];
    api.database.mockImplementation(async (): Promise<DbTable> => ({ table: 28, columns: COLUMNS, views }));
    api.viewRows.mockImplementation(async (_t: number, view: number) =>
      view === 2
        ? rows(KANBAN_VIEW, { groups: [{ value: 10, count: 1 }, { value: 11, count: 1 }, { value: null, count: 1 }] })
        : rows(TABLE_VIEW),
    );
    api.members.mockResolvedValue(MEMBERS);
    api.me.mockResolvedValue({ id: 10 });
    api.updateRow.mockResolvedValue(ROWS[0]);
    api.updateView.mockResolvedValue(TABLE_VIEW);
  });

  it("hien_avatar_chu_cai_dau_va_ten_nguoi_da_chon", async () => {
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    const first = await screen.findByTitle("an");
    expect(first.textContent).toContain("A");
    expect(screen.getByTitle("bình").textContent).toContain("B");
  });

  it("chon_them_nguoi_gui_mang_ma_nguoi_va_bo_het_thi_gui_null", async () => {
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    await screen.findByTitle("an");
    const open = screen.getAllByLabelText("Chọn người cho cột Phụ trách");
    // Hàng "Rà soát" chưa có ai: chọn Bình.
    fireEvent.click(open[1]);
    const menu = screen.getByRole("group", { name: "Người của cột Phụ trách" });
    fireEvent.click(within(menu).getByRole("checkbox", { name: /bình/ }));
    await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 30, { cells: { "1": [11] } }));
    cleanup();
    // Hàng có hai người: bỏ An, rồi bỏ cả hai thì xoá ô.
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    await screen.findByTitle("an");
    fireEvent.click(screen.getAllByLabelText("Chọn người cho cột Phụ trách")[0]);
    fireEvent.click(within(screen.getByRole("group", { name: "Người của cột Phụ trách" })).getByRole("checkbox", { name: /an/ }));
    await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 29, { cells: { "1": [11] } }));
  });

  it("nguoi_chi_xem_thay_avatar_nhung_khong_co_nut_chon", async () => {
    render(<DatabaseView table={28} workspace={5} canEdit={false} onOpen={() => {}} />);
    await screen.findByTitle("an");
    expect(screen.queryByLabelText("Chọn người cho cột Phụ trách")).toBeNull();
  });

  it("nut_cua_toi_bat_tat_bo_loc_nguoi_la_toi", async () => {
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("button", { name: /Của tôi/ }));
    await waitFor(() =>
      expect(api.updateView).toHaveBeenCalledWith(28, 1, { filter: { all: [{ column: 1, op: "eq", value: "me" }] } }),
    );
    // Đã bật: bấm lại thì bỏ điều kiện.
    views = [{ ...TABLE_VIEW, filter: { all: [{ column: 1, op: "eq", value: "me" }] } }, KANBAN_VIEW];
    cleanup();
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    const pressed = await screen.findByRole("button", { name: /Của tôi/ });
    await waitFor(() => expect(pressed.getAttribute("aria-pressed")).toBe("true"));
    fireEvent.click(pressed);
    await waitFor(() => expect(api.updateView).toHaveBeenLastCalledWith(28, 1, { filter: null }));
  });

  it("bang_loc_cot_nguoi_chi_co_phep_la_khong_la_trong_va_chon_toi_hoac_thanh_vien", async () => {
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("button", { name: /^Lọc/ }));
    fireEvent.change(screen.getByLabelText("Cột để lọc"), { target: { value: "1" } });
    const ops = within(screen.getByLabelText("Phép so")).getAllByRole("option").map((o) => o.textContent);
    expect(ops).toEqual(["là", "không là", "trống", "không trống"]);
    const values = within(screen.getByLabelText("Giá trị")).getAllByRole("option").map((o) => o.textContent);
    expect(values).toEqual(["tôi", "bình"]);
    fireEvent.change(screen.getByLabelText("Giá trị"), { target: { value: "11" } });
    fireEvent.click(screen.getByRole("button", { name: "Thêm điều kiện" }));
    await waitFor(() =>
      expect(api.updateView).toHaveBeenCalledWith(28, 1, { filter: { all: [{ column: 1, op: "eq", value: 11 }] } }),
    );
  });

  it("kanban_nhom_theo_nguoi_the_hai_nguoi_nam_o_ca_hai_cot_va_keo_the_gui_ma_nguoi", async () => {
    render(<DatabaseView table={28} workspace={5} canEdit onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("tab", { name: /Kanban/ }));
    const an = await screen.findByLabelText("Cột an");
    const binh = screen.getByLabelText("Cột bình");
    expect(an.textContent).toContain("Viết đặc tả");
    expect(binh.textContent).toContain("Viết đặc tả");
    expect(screen.getByLabelText("Cột Trống").textContent).toContain("Rà soát");
    const card = within(screen.getByLabelText("Cột Trống")).getByRole("button", { name: "Rà soát" }).closest("article")!;
    fireEvent.dragStart(card);
    fireEvent.drop(binh);
    await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 30, { view: 2, group: 11 }));
  });
});
