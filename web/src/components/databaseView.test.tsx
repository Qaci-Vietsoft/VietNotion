import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { DbTable, DbView, DbViewRows } from "../api";
import { DatabaseView } from "./DatabaseView";

/**
 * Bảng dữ liệu (NOT-07.1). Lọc, sắp theo tiếng Việt và nhóm do máy chủ làm và đã có bài kiểm trên
 * PostgreSQL thật (`databases_*`); ở đây kiểm phần giao diện quyết định:
 *
 * - sửa ô thì **gửi đúng giá trị đúng kiểu lên máy chủ** (lỗi từng gặp khi thử: ô hiện chữ nhưng
 *   chưa lưu — nhìn ô nhập không chứng minh được gì, phải xem lời gọi API);
 * - đổi sang chế độ xem mới thì hiện hàng **của chính chế độ xem đó** (lỗi đã gặp: Kanban vừa tạo
 *   nạp nhầm hàng của Bảng vì một closure cũ).
 */

const api = vi.hoisted(() => ({
  database: vi.fn(),
  viewRows: vi.fn(),
  updateRow: vi.fn(),
  addRow: vi.fn(),
  createView: vi.fn(),
  updateView: vi.fn(),
  addColumn: vi.fn(),
  updateColumn: vi.fn(),
  deleteColumn: vi.fn(),
  trashPage: vi.fn(),
  restorePage: vi.fn(),
}));
vi.mock("../api", () => ({ api, ApiError: class extends Error {} }));

const TABLE_VIEW: DbView = {
  id: 1, name: "Bảng", kind: "table", group_by: null, hidden_columns: [], column_order: [], filter: null, sorts: [],
};
const KANBAN_VIEW: DbView = { ...TABLE_VIEW, id: 2, name: "Kanban", kind: "kanban", group_by: 1 };
const COLUMNS = [
  { id: 1, name: "Trạng thái", kind: "select" as const, required: false },
  { id: 2, name: "Điểm", kind: "number" as const, required: false },
];
const ROW = { id: 29, title: "Viết đặc tả", table: 28, trashed: false, cells: { "1": "Đang làm" } };

function rows(view: DbView, extra: Partial<DbViewRows> = {}): DbViewRows {
  return { view, visible_columns: COLUMNS, count: 1, rows: [ROW], next_cursor: null, groups: null, ...extra };
}

describe("Bảng dữ liệu", () => {
  let views: DbView[];
  beforeEach(() => {
    vi.clearAllMocks();
    views = [TABLE_VIEW];
    api.database.mockImplementation(async (): Promise<DbTable> => ({ table: 28, columns: COLUMNS, views }));
    api.viewRows.mockImplementation(async (_table: number, view: number) =>
      view === 2
        ? rows(KANBAN_VIEW, { groups: [{ value: "Đang làm", count: 1 }, { value: "Xong", count: 0 }] })
        : rows(TABLE_VIEW),
    );
    api.updateRow.mockResolvedValue(ROW);
  });

  it("sua_ten_hang_gui_len_may_chu", async () => {
    render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
    const title = await screen.findByLabelText("Tên hàng");
    fireEvent.change(title, { target: { value: "Viết đặc tả bản 2" } });
    fireEvent.blur(title);
    await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 29, { title: "Viết đặc tả bản 2" }));
  });

  it("sua_o_gui_dung_kieu_cot", async () => {
    render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
    const score = await screen.findByLabelText("Điểm của Viết đặc tả");
    fireEvent.change(score, { target: { value: "7" } });
    fireEvent.blur(score);
    // Cột Số gửi số, không gửi chuỗi "7".
    await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 29, { cells: { "2": 7 } }));
  });

  it("khong_doi_gia_tri_thi_khong_goi_may_chu", async () => {
    render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
    const status = await screen.findByLabelText("Trạng thái của Viết đặc tả");
    fireEvent.blur(status);
    expect(api.updateRow).not.toHaveBeenCalled();
  });

  it("kanban_vua_tao_hien_hang_cua_chinh_no", async () => {
    api.createView.mockImplementation(async () => {
      views = [TABLE_VIEW, KANBAN_VIEW];
      return KANBAN_VIEW;
    });
    render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("button", { name: "＋ Kanban" }));
    const board = await screen.findByLabelText("Kanban theo Trạng thái");
    await waitFor(() => expect(board.textContent).toContain("Viết đặc tả"));
    expect(screen.getByLabelText("Cột Xong")).toBeTruthy();
  });

  it("keo_the_sang_cot_khac_doi_gia_tri_nhom", async () => {
    views = [TABLE_VIEW, KANBAN_VIEW];
    render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("tab", { name: /Kanban/ }));
    const card = (await screen.findByRole("button", { name: "Viết đặc tả" })).closest("article")!;
    fireEvent.dragStart(card);
    fireEvent.drop(screen.getByLabelText("Cột Xong"));
    await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 29, { view: 2, group: "Xong" }));
  });

  it("cot_kanban_rong_khong_bien_mat", async () => {
    // Lỗi đã gặp: kéo thẻ cuối ra khỏi "Xong" thì cột "Xong" biến mất, không kéo về được.
    views = [TABLE_VIEW, KANBAN_VIEW];
    let moved = false;
    api.updateRow.mockImplementation(async () => {
      moved = true;
      return ROW;
    });
    api.viewRows.mockImplementation(async (_t: number, view: number) =>
      view === 2
        ? rows(KANBAN_VIEW, {
            groups: moved ? [{ value: "Đang làm", count: 1 }] : [{ value: "Đang làm", count: 0 }, { value: "Xong", count: 1 }],
            rows: [{ ...ROW, cells: { "1": moved ? "Đang làm" : "Xong" } }],
          })
        : rows(TABLE_VIEW),
    );
    render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
    fireEvent.click(await screen.findByRole("tab", { name: /Kanban/ }));
    const card = (await screen.findByRole("button", { name: "Viết đặc tả" })).closest("article")!;
    fireEvent.dragStart(card);
    fireEvent.drop(screen.getByLabelText("Cột Đang làm"));
    await waitFor(() => expect(api.updateRow).toHaveBeenCalled());
    await waitFor(() => expect(screen.getByLabelText("Cột Đang làm").textContent).toContain("Viết đặc tả"));
    expect(screen.getByLabelText("Cột Xong")).toBeTruthy();
  });

  it("nguoi_chi_xem_khong_sua_duoc", async () => {
    render(<DatabaseView table={28} canEdit={false} onOpen={() => {}} />);
    await screen.findByText("Viết đặc tả");
    expect(screen.queryByLabelText("Tên hàng")).toBeNull();
    expect(screen.queryByRole("button", { name: "＋ Hàng mới" })).toBeNull();
  });

  describe("thêm, dời, xoá hàng và cột", () => {
    const ROW2 = { id: 30, title: "Rà soát", table: 28, trashed: false, cells: {} };
    beforeEach(() => {
      api.viewRows.mockImplementation(async () => rows(TABLE_VIEW, { rows: [ROW, ROW2], count: 2 }));
      api.addRow.mockResolvedValue(ROW);
      api.addColumn.mockResolvedValue(COLUMNS[0]);
      api.updateColumn.mockResolvedValue(COLUMNS[0]);
      api.trashPage.mockResolvedValue({ trashed: 29 });
      api.restorePage.mockResolvedValue({ restored: 29 });
    });
    const openRowMenu = async (title: string) =>
      fireEvent.click(await screen.findByRole("button", { name: `Thao tác với hàng ${title}` }));
    const item = (name: string) => screen.getByRole("menuitem", { name });

    it("chen_hang_phia_tren_va_phia_duoi", async () => {
      render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
      await openRowMenu("Rà soát");
      fireEvent.click(item("↑ Thêm hàng phía trên"));
      await waitFor(() => expect(api.addRow).toHaveBeenCalledWith(28, { title: "", before: 30 }));
      await openRowMenu("Viết đặc tả");
      fireEvent.click(item("↓ Thêm hàng phía dưới"));
      await waitFor(() => expect(api.addRow).toHaveBeenLastCalledWith(28, { title: "", after: 29 }));
    });

    it("chuyen_hang_len_xuong_va_khoa_o_dau_cuoi", async () => {
      render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
      await openRowMenu("Viết đặc tả");
      expect((item("Chuyển lên") as HTMLButtonElement).disabled).toBe(true);
      fireEvent.click(item("Chuyển xuống"));
      await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 29, { after: 30 }));
    });

    it("dang_sap_xep_thi_khong_cho_doi_cho_tay", async () => {
      const sortedView = { ...TABLE_VIEW, sorts: [{ column: 2 }] };
      views = [sortedView];
      api.viewRows.mockImplementation(async () => rows(sortedView, { rows: [ROW, ROW2], count: 2 }));
      render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
      await openRowMenu("Rà soát");
      expect((item("Chuyển lên") as HTMLButtonElement).disabled).toBe(true);
      expect(item("Chuyển lên").getAttribute("title")).toMatch(/bỏ sắp xếp/);
    });

    it("keo_tha_hang_dat_truoc_hoac_sau_theo_nua_dong", async () => {
      render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
      await screen.findByRole("button", { name: "Thao tác với hàng Rà soát" });
      const target = screen.getByRole("button", { name: "Thao tác với hàng Viết đặc tả" }).closest("tr")!;
      target.getBoundingClientRect = () => ({ top: 100, height: 40 }) as DOMRect;
      const data = { types: ["text/vn-dbrow"], getData: () => "30" };
      fireEvent.dragOver(target, { dataTransfer: data, clientY: 105 });
      fireEvent.drop(target, { dataTransfer: data });
      await waitFor(() => expect(api.updateRow).toHaveBeenCalledWith(28, 30, { before: 29 }));
    });

    it("xoa_hang_vao_thung_rac_va_hoan_tac", async () => {
      render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
      await openRowMenu("Rà soát");
      fireEvent.click(item("Xoá hàng"));
      await waitFor(() => expect(api.trashPage).toHaveBeenCalledWith(30));
      fireEvent.click(await screen.findByRole("button", { name: "Hoàn tác" }));
      await waitFor(() => expect(api.restorePage).toHaveBeenCalledWith(30));
    });

    it("them_cot_trai_phai_va_chuyen_cot", async () => {
      render(<DatabaseView table={28} canEdit onOpen={() => {}} />);
      fireEvent.click(await screen.findByRole("button", { name: /Điểm/ }));
      fireEvent.click(item("← Thêm cột bên trái"));
      await waitFor(() => expect(api.addColumn).toHaveBeenCalledWith(28, { name: "Cột mới", kind: "text", before: 2 }));
      fireEvent.click(await screen.findByRole("button", { name: /Điểm/ }));
      expect((item("Chuyển sang phải →") as HTMLButtonElement).disabled).toBe(true);
      fireEvent.click(item("← Chuyển sang trái"));
      await waitFor(() => expect(api.updateColumn).toHaveBeenCalledWith(28, 2, { before: 1 }));
    });
  });
});
