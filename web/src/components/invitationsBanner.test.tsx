import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Invitation } from "../api";
import { InvitationsBanner } from "./InvitationsBanner";

const fake = vi.hoisted(() => ({ acceptInvitation: vi.fn(), declineInvitation: vi.fn() }));
vi.mock("../api", async () => {
  const real = await vi.importActual<typeof import("../api")>("../api");
  return { ...real, api: fake };
});

const base = { subject: "binh@vnu.edu.vn", workspace_id: 3, workspace_name: "Nhóm An", invited_by: "an@vnu.edu.vn", created_at: "" };
const PAGE: Invitation = { ...base, id: 1, workspace_role: "member", page_id: 8, page_title: "Kế hoạch", page_role: "commenter" };
const SPACE: Invitation = { ...base, id: 2, workspace_role: "member", page_id: null, page_title: null, page_role: null };

afterEach(cleanup);

describe("Lời mời dành cho bạn", () => {
  it("khong_co_loi_moi_thi_khong_hien_gi", () => {
    const { container } = render(<InvitationsBanner invitations={[]} onChanged={() => {}} onAccepted={() => {}} />);
    expect(container.textContent).toBe("");
  });

  it("chap_nhan_loi_moi_trang_thi_mo_trang_do", async () => {
    fake.acceptInvitation.mockResolvedValue({ workspace: 3, workspace_name: "Nhóm An", page: 8 });
    const onAccepted = vi.fn();
    const onChanged = vi.fn();
    render(<InvitationsBanner invitations={[PAGE, SPACE]} onChanged={onChanged} onAccepted={onAccepted} />);
    expect(screen.getByText(/chia sẻ trang/).textContent).toContain("Bình luận");
    fireEvent.click(screen.getAllByRole("button", { name: "Chấp nhận" })[0]);
    await waitFor(() => expect(onAccepted).toHaveBeenCalledWith(3, 8, "Đã mở trang “Kế hoạch” được chia sẻ."));
    expect(onChanged).toHaveBeenCalled();
  });

  it("tu_choi_khong_vao_khong_gian", async () => {
    fake.declineInvitation.mockResolvedValue({ status: "declined" });
    const onAccepted = vi.fn();
    const onChanged = vi.fn();
    render(<InvitationsBanner invitations={[SPACE]} onChanged={onChanged} onAccepted={onAccepted} />);
    fireEvent.click(screen.getByRole("button", { name: "Từ chối" }));
    await waitFor(() => expect(fake.declineInvitation).toHaveBeenCalledWith(2));
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    expect(onAccepted).not.toHaveBeenCalled();
  });
});
