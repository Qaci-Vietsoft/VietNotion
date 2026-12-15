import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { PageNode } from "../api";
import { Sidebar, buildTree } from "./Sidebar";

/** Thanh bên theo vai trò: nút sửa chỉ hiện ở trang mình sửa được; mục "Được chia sẻ với tôi". */

const pages: PageNode[] = [
  { id: 1, parent_id: null, title: "Của tôi", depth: 1, role: "owner" },
  { id: 2, parent_id: null, title: "Chỉ xem", depth: 1, role: "viewer" },
  { id: 3, parent_id: 2, title: "Con chỉ xem", depth: 2, role: "viewer" },
];

function mount(shared: PageNode[] = []) {
  const handlers = {
    onSelect: vi.fn(),
    onCreateChild: vi.fn(),
    onCreateRoot: vi.fn(),
    onTrash: vi.fn(),
    onRestore: vi.fn(),
    onMove: vi.fn(),
  };
  render(
    <Sidebar
      tree={buildTree(pages, [1, 2])}
      shared={buildTree(shared, shared.filter((p) => p.depth === 1).map((p) => p.id))}
      trash={[]}
      selected={null}
      {...handlers}
    />,
  );
  return handlers;
}

describe("thanh bên theo vai trò", () => {
  it("trang_chi_xem_khong_co_nut_them_con_va_thung_rac", () => {
    mount();
    expect(screen.getAllByTitle("Thêm trang con")).toHaveLength(1);
    expect(screen.getAllByTitle("Bỏ vào thùng rác")).toHaveLength(1);
    expect(screen.getAllByTitle("Bạn chỉ có quyền xem trang này")).toHaveLength(2);
    const row = (title: string) => screen.getByRole("button", { name: title }).closest(".vn-tree-row")!;
    expect(row("Của tôi").getAttribute("draggable")).toBe("true");
    expect(row("Chỉ xem").getAttribute("draggable")).toBe("false");
  });

  it("tha_trang_len_trang_chi_xem_khong_chuyen", () => {
    const { onMove } = mount();
    const target = screen.getByRole("button", { name: "Chỉ xem" }).closest(".vn-tree-row")!;
    fireEvent.drop(target, { dataTransfer: { getData: () => "1" } });
    expect(onMove).not.toHaveBeenCalled();
  });

  it("muc_duoc_chia_se_hien_trang_va_cay_con_mo_duoc", () => {
    const { onSelect } = mount([
      { id: 9, parent_id: null, title: "Kế hoạch riêng", depth: 1, role: "editor" },
      { id: 10, parent_id: 9, title: "Phụ lục", depth: 2, role: "editor" },
    ]);
    const section = screen.getByRole("region", { name: "Được chia sẻ với tôi" });
    expect(section.textContent).toContain("Kế hoạch riêng");
    expect(section.textContent).toContain("Phụ lục");
    fireEvent.click(screen.getByRole("button", { name: "Phụ lục" }));
    expect(onSelect).toHaveBeenCalledWith(10);
  });

  it("khong_co_trang_duoc_chia_se_thi_khong_hien_muc", () => {
    mount();
    expect(screen.queryByRole("region", { name: "Được chia sẻ với tôi" })).toBeNull();
  });
});

describe("thanh bên chia mục như Notion", () => {
  const roots: PageNode[] = [
    { id: 10, parent_id: null, title: "Sổ tay", depth: 1, role: "editor", shared_with_workspace: true },
    { id: 11, parent_id: null, title: "Nháp của tôi", depth: 1, role: "owner", shared_with_workspace: false, mine: true },
  ];
  const handlers = () => ({
    onSelect: vi.fn(),
    onCreateChild: vi.fn(),
    onCreateRoot: vi.fn(),
    onTrash: vi.fn(),
    onRestore: vi.fn(),
    onMove: vi.fn(),
  });

  it("trang_chung_va_trang_rieng_nam_o_hai_muc_moi_muc_co_nut_tao_dung_loai", () => {
    const on = handlers();
    render(<Sidebar tree={buildTree(roots, [10, 11])} trash={[]} selected={null} workspaceName="Công ty" {...on} />);
    const common = screen.getByRole("region", { name: "Không gian chung" });
    const personal = screen.getByRole("region", { name: "Riêng tư" });
    expect(common.textContent).toContain("Sổ tay");
    expect(common.textContent).not.toContain("Nháp của tôi");
    expect(personal.textContent).toContain("Nháp của tôi");
    fireEvent.click(screen.getByRole("button", { name: "Trang mới cho cả không gian" }));
    expect(on.onCreateRoot).toHaveBeenLastCalledWith(false);
    fireEvent.click(screen.getByRole("button", { name: "Trang riêng tư mới" }));
    expect(on.onCreateRoot).toHaveBeenLastCalledWith(true);
  });

  it("khach_khong_co_nut_tao_trang_ngoai_cung", () => {
    const { onCreateRoot: _unused, ...rest } = handlers();
    render(<Sidebar tree={buildTree([roots[0]], [10])} trash={[]} selected={null} {...rest} />);
    expect(screen.queryByRole("button", { name: "Trang mới cho cả không gian" })).toBeNull();
    expect(screen.queryByRole("region", { name: "Riêng tư" })).toBeNull();
  });
});
