import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Invitation, PagePermissions, WorkspaceMember } from "../api";
import { linkedPage } from "../links";
import { SharePanel } from "./SharePanel";

/**
 * Bài kiểm cho hộp chia sẻ trang.
 *
 * **Lớp gọi API bị thay bằng bản giả.** Điều cần kiểm ở đây là hộp dựng đúng từ dữ liệu máy chủ
 * trả về và gọi đúng đường khi người dùng bấm — quyền có đúng hay không đã được kiểm ở phía máy
 * chủ (`crates/server/tests/sharing_api.rs`), chạy trên PostgreSQL thật. Sau mỗi thao tác đổi
 * quyền, hộp phải **đọc lại từ máy chủ** chứ không tự sửa danh sách trong tay.
 *
 * Mọi truy vấn theo vai trò đều kèm `hidden: true`: hộp thoại dựng trên `<dialog>`, mà jsdom
 * chưa có `showModal`, nên ruột hộp nằm ngoài cây trợ năng. Trong trình duyệt thật thì hộp mở
 * bình thường.
 */

const permissions = vi.hoisted(() => vi.fn());
const members = vi.hoisted(() => vi.fn());
const grant = vi.hoisted(() => vi.fn());
const revoke = vi.hoisted(() => vi.fn());
const setInheritance = vi.hoisted(() => vi.fn());
const setGeneralAccess = vi.hoisted(() => vi.fn());
const me = vi.hoisted(() => vi.fn());
const pageInvitations = vi.hoisted(() => vi.fn());
const inviteToPage = vi.hoisted(() => vi.fn());
const revokeInvitation = vi.hoisted(() => vi.fn());

vi.mock("../api", () => ({
  api: {
    permissions,
    members,
    grant,
    revoke,
    setInheritance,
    setGeneralAccess,
    me,
    pageInvitations,
    inviteToPage,
    revokeInvitation,
  },
}));

// Phần xuất bản công khai có bài kiểm riêng (publishSection.test.tsx); ở đây chỉ kiểm quyền.
vi.mock("./PublishSection", () => ({ PublishSection: () => null }));

const PRIVATE: PagePermissions = {
  inherit: true,
  grants: [{ id: 1, subject: "dev:chủ", role: "owner" }],
  people: [
    { id: 1, subject: "dev:chủ", role: "owner", guest: false, explicit: true },
    { id: 4, subject: "ngoc@vnu.edu.vn", role: "viewer", guest: true, explicit: true },
    { id: 2, subject: "dev:quản trị", role: "editor", guest: false, explicit: false },
  ],
  parent: { id: 1, title: "Quy trình" },
  member_role: null,
  general: null,
  member_count: 3,
};

const TEAM: WorkspaceMember[] = [
  { id: 1, subject: "dev:chủ", role: "member" },
  { id: 2, subject: "dev:quản trị", role: "admin" },
  { id: 3, subject: "dev:thành viên", role: "member" },
  { id: 4, subject: "ngoc@vnu.edu.vn", role: "guest" },
];

const WAITING: Invitation = {
  id: 9,
  subject: "lan@vnu.edu.vn",
  workspace_id: 1,
  workspace_name: "Công ty",
  workspace_role: "guest",
  page_id: 2,
  page_title: "Nghỉ phép",
  page_role: "commenter",
  invited_by: "dev:chủ",
  created_at: "2026-12-15T00:00:00Z",
};

function mount() {
  const onChanged = vi.fn();
  render(
    <SharePanel page={2} workspace={1} workspaceName="Công ty" title="Nghỉ phép" onClose={() => {}} onChanged={onChanged} />,
  );
  return onChanged;
}

const field = () => screen.findByLabelText("Thêm người: tên thành viên hoặc email");

describe("Hộp chia sẻ trang", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    permissions.mockResolvedValue(PRIVATE);
    members.mockResolvedValue(TEAM);
    pageInvitations.mockResolvedValue([WAITING]);
    grant.mockResolvedValue(undefined);
    revoke.mockResolvedValue(undefined);
    setInheritance.mockResolvedValue({ inherit: false });
    setGeneralAccess.mockResolvedValue({ member_role: "viewer" });
    inviteToPage.mockResolvedValue({ status: "granted" });
    revokeInvitation.mockResolvedValue(undefined);
    // Người đang mở hộp là "chủ" (id 1).
    me.mockResolvedValue({ id: 1 });
  });

  it("liet_ke_nguoi_co_quyen_khach_va_loi_moi_dang_cho", async () => {
    mount();
    expect(await screen.findByText("chủ")).toBeTruthy();
    expect(screen.getByText("(bạn)")).toBeTruthy();
    // Không lộ tiền tố `dev:` của tầng đăng nhập.
    expect(screen.queryByText(/dev:/)).toBeNull();
    expect(screen.getByText("Khách")).toBeTruthy();
    // Người chỉ có quyền nhờ trang cha thì ghi rõ, và không có nút gỡ (gỡ ở trang cha).
    expect(screen.getByText("Theo trang cha")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Gỡ quyền của quản trị", hidden: true })).toBeNull();
    expect(screen.getByRole("button", { name: "Gỡ quyền của ngoc@vnu.edu.vn", hidden: true })).toBeTruthy();
    expect(screen.getByText("Đang chờ chấp nhận · Bình luận")).toBeTruthy();
  });

  it("go_ten_khong_dau_goi_y_thanh_vien_enter_la_moi", async () => {
    const onChanged = mount();
    const input = await field();
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "thanh" } });
    // Chỉ gợi ý người chưa có trong danh sách người có quyền.
    const list = screen.getByRole("listbox", { name: "Thành viên trong không gian", hidden: true });
    const options = [...list.querySelectorAll('[role="option"]')].map((option) => option.textContent);
    expect(options).toEqual(["Tthành viên"]);
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.submit(input.closest("form")!);
    await waitFor(() => expect(inviteToPage).toHaveBeenCalledWith(2, "dev:thành viên", "editor"));
    await waitFor(() => expect(onChanged).toHaveBeenCalledWith("Đã chia sẻ trang cho thành viên."));
    await waitFor(() => expect(permissions).toHaveBeenCalledTimes(2));
  });

  it("moi_nguoi_ngoai_bang_email_voi_quyen_da_chon", async () => {
    inviteToPage.mockResolvedValue({ status: "invited" });
    const onChanged = mount();
    const input = await field();
    fireEvent.change(input, { target: { value: "binh@vnu.edu.vn" } });
    expect(screen.getByText(/chấp nhận xong họ chỉ thấy trang này/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Quyền cho người được mời"), { target: { value: "viewer" } });
    fireEvent.click(screen.getByRole("button", { name: "Mời", hidden: true }));
    await waitFor(() => expect(inviteToPage).toHaveBeenCalledWith(2, "binh@vnu.edu.vn", "viewer"));
    await waitFor(() =>
      expect(onChanged).toHaveBeenCalledWith(
        "Đã gửi lời mời tới binh@vnu.edu.vn. Người đó thấy trang sau khi bấm chấp nhận.",
      ),
    );
  });

  it("doi_va_go_quyen_ngay_tai_dong", async () => {
    mount();
    fireEvent.change(await screen.findByLabelText("Quyền của ngoc@vnu.edu.vn"), { target: { value: "editor" } });
    await waitFor(() => expect(grant).toHaveBeenCalledWith(2, 4, "editor"));
    fireEvent.click(screen.getByRole("button", { name: "Gỡ quyền của ngoc@vnu.edu.vn", hidden: true }));
    await waitFor(() => expect(revoke).toHaveBeenCalledWith(2, 4));
    // Chính mình thì không có ô đổi quyền.
    expect(screen.queryByLabelText("Quyền của chủ")).toBeNull();
  });

  it("huy_loi_moi_dang_cho", async () => {
    mount();
    fireEvent.click(await screen.findByRole("button", { name: "Huỷ lời mời", hidden: true }));
    await waitFor(() => expect(revokeInvitation).toHaveBeenCalledWith(9));
  });

  it("quyen_chung_mo_cho_moi_thanh_vien_roi_doi_muc_quyen", async () => {
    const onChanged = mount();
    expect(await screen.findByText("Chỉ những người ở trên mở được trang này.")).toBeTruthy();
    permissions.mockResolvedValue({
      ...PRIVATE,
      member_role: "viewer",
      general: { role: "viewer", from_page_id: 2, from_title: "Nghỉ phép", inherited: false },
    });
    fireEvent.change(screen.getByLabelText("Ai mở được trang này"), { target: { value: "workspace" } });
    await waitFor(() => expect(setGeneralAccess).toHaveBeenCalledWith(2, "viewer"));
    await waitFor(() => expect(onChanged).toHaveBeenCalledWith("Mọi người trong không gian giờ có quyền chỉ xem."));
    expect(await screen.findByText("3 thành viên mở được trang này. Khách không tính.")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Quyền của mọi thành viên"), { target: { value: "editor" } });
    await waitFor(() => expect(setGeneralAccess).toHaveBeenLastCalledWith(2, "editor"));
    fireEvent.change(screen.getByLabelText("Ai mở được trang này"), { target: { value: "invited" } });
    await waitFor(() => expect(setGeneralAccess).toHaveBeenLastCalledWith(2, null));
  });

  it("trang_con_noi_ro_dang_theo_trang_cha_nao", async () => {
    permissions.mockResolvedValue({
      ...PRIVATE,
      general: { role: "commenter", from_page_id: 1, from_title: "Quy trình", inherited: true },
    });
    mount();
    expect(await screen.findByText(/mở được trang này \(theo trang “Quy trình”\)/)).toBeTruthy();
    const inherit = screen.getByLabelText(/Theo quyền của trang cha “Quy trình”/) as HTMLInputElement;
    expect(inherit.checked).toBe(true);
    fireEvent.click(inherit);
    await waitFor(() => expect(setInheritance).toHaveBeenCalledWith(2, false));
  });

  it("trang_ngoai_cung_khong_noi_toi_trang_cha", async () => {
    permissions.mockResolvedValue({ ...PRIVATE, parent: null });
    mount();
    await screen.findByText("chủ");
    expect(screen.queryByText(/trang cha “/)).toBeNull();
  });

  it("sao_chep_lien_ket_toi_dung_trang", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    mount();
    fireEvent.click(await screen.findByRole("button", { name: "Sao chép liên kết", hidden: true }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(expect.stringMatching(/#\/p\/2$/)));
    expect(await screen.findByText("Đã chép liên kết")).toBeTruthy();
  });

  it("lien_ket_trang_doc_duoc_dung_dang", () => {
    expect(linkedPage("#/p/42")).toBe(42);
    expect(linkedPage("#/p/")).toBeNull();
    expect(linkedPage("#page-3")).toBeNull();
    expect(linkedPage("")).toBeNull();
  });
});
