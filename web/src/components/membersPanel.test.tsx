import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { MembersPanel } from "./MembersPanel";

/** Màn thành viên: quản trị thêm bằng tên đăng nhập, lỗi máy chủ nói thành câu dễ hiểu. */

const fake = vi.hoisted(() => ({ members: vi.fn(), addMember: vi.fn(), removeMember: vi.fn() }));
vi.mock("../api", async () => {
  const real = await vi.importActual<typeof import("../api")>("../api");
  return { ...real, api: fake };
});
import { ApiError } from "../api";

beforeEach(() => {
  for (const fn of Object.values(fake)) fn.mockReset();
  fake.members.mockResolvedValue([
    { id: 1, subject: "dev:An", role: "admin" },
    { id: 2, subject: "dev:Bình", role: "member" },
  ]);
});

function mount(isAdmin = true) {
  render(<MembersPanel workspace={5} workspaceName="Nhóm" isAdmin={isAdmin} me={1} onClose={() => {}} />);
}

describe("thành viên không gian", () => {
  it("quan_tri_them_bang_ten_dang_nhap", async () => {
    fake.addMember.mockResolvedValue({ id: 3, subject: "dev:Chi", role: "member" });
    mount();
    fireEvent.change(await screen.findByLabelText("Tên người cần thêm"), { target: { value: "Chi" } });
    fireEvent.click(screen.getByRole("button", { name: "Thêm", hidden: true }));
    await waitFor(() => expect(fake.addMember).toHaveBeenCalledWith(5, "Chi", "member"));
    expect(await screen.findByText("Đã thêm Chi vào “Nhóm”.")).toBeTruthy();
    expect(fake.members).toHaveBeenCalledTimes(2);
  });

  it("ten_chua_dang_nhap_bao_ro_ly_do", async () => {
    fake.addMember.mockRejectedValue(new ApiError(404, "Not Found"));
    mount();
    fireEvent.change(await screen.findByLabelText("Tên người cần thêm"), { target: { value: "Dũng" } });
    fireEvent.click(screen.getByRole("button", { name: "Thêm", hidden: true }));
    expect(await screen.findByText(/Chưa có tài khoản nào tên “Dũng”/)).toBeTruthy();
  });

  it("khong_co_nut_moi_chinh_minh_ra", async () => {
    mount();
    await screen.findByText("Bình");
    expect(screen.getAllByRole("button", { name: "Mời ra", hidden: true })).toHaveLength(1);
  });

  it("thanh_vien_thuong_chi_xem_danh_sach", async () => {
    mount(false);
    await screen.findByText("Bình");
    expect(screen.queryByLabelText("Tên người cần thêm")).toBeNull();
    expect(screen.queryByRole("button", { name: "Mời ra", hidden: true })).toBeNull();
  });
});
