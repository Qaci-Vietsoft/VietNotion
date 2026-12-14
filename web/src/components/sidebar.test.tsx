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
