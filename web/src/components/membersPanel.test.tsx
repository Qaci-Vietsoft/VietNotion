import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { MembersPanel } from "./MembersPanel";

/** Màn thành viên: quản trị gửi lời mời (người nhận phải chấp nhận), lỗi máy chủ nói thành câu dễ hiểu. */

const fake = vi.hoisted(() => ({
  members: vi.fn(),
  removeMember: vi.fn(),
  inviteToWorkspace: vi.fn(),
  workspaceInvitations: vi.fn(),
  revokeInvitation: vi.fn(),
}));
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
  fake.workspaceInvitations.mockResolvedValue([]);
  fake.revokeInvitation.mockResolvedValue(undefined);
});

function mount(isAdmin = true) {
  render(<MembersPanel workspace={5} workspaceName="Nhóm" isAdmin={isAdmin} me={1} onClose={() => {}} />);
}

describe("thành viên không gian", () => {
  it("quan_tri_gui_loi_moi_mac_dinh_la_thanh_vien", async () => {
    fake.inviteToWorkspace.mockResolvedValue({ status: "invited", invitation: { id: 4 } });
    mount();
    fireEvent.change(await screen.findByLabelText("Email người cần mời"), { target: { value: "chi@vnu.edu.vn" } });
    fake.workspaceInvitations.mockResolvedValue([
      { id: 4, subject: "chi@vnu.edu.vn", workspace_role: "member", workspace_id: 5, workspace_name: "Nhóm", page_id: null, page_title: null, page_role: null, invited_by: "dev:An", created_at: "" },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Gửi lời mời", hidden: true }));
    await waitFor(() => expect(fake.inviteToWorkspace).toHaveBeenCalledWith(5, "chi@vnu.edu.vn", "member"));
    expect(await screen.findByText(/Đã gửi lời mời tới chi@vnu.edu.vn/)).toBeTruthy();
    expect(await screen.findByText("Đang chờ chấp nhận")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Huỷ lời mời", hidden: true }));
    await waitFor(() => expect(fake.revokeInvitation).toHaveBeenCalledWith(4));
  });

  it("nguoi_da_trong_khong_gian_bao_ro_ly_do", async () => {
    fake.inviteToWorkspace.mockRejectedValue(new ApiError(422, "Người này đã ở trong không gian."));
    mount();
    fireEvent.change(await screen.findByLabelText("Email người cần mời"), { target: { value: "Bình" } });
    fireEvent.click(screen.getByRole("button", { name: "Gửi lời mời", hidden: true }));
    expect(await screen.findByText("Người này đã ở trong không gian.")).toBeTruthy();
  });

  it("khong_co_nut_moi_chinh_minh_ra", async () => {
    mount();
    await screen.findByText("Bình");
    expect(screen.getAllByRole("button", { name: "Mời ra", hidden: true })).toHaveLength(1);
  });

  it("thanh_vien_thuong_chi_xem_danh_sach", async () => {
    mount(false);
    await screen.findByText("Bình");
    expect(screen.queryByLabelText("Email người cần mời")).toBeNull();
    expect(screen.queryByRole("button", { name: "Mời ra", hidden: true })).toBeNull();
    expect(fake.workspaceInvitations).not.toHaveBeenCalled();
  });
});
