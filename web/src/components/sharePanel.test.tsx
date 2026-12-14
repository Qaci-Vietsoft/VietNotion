import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { PagePermissions, WorkspaceMember } from "../api";
import { SharePanel } from "./SharePanel";

/**
 * Bài kiểm cho màn hình chia sẻ trang.
 *
 * **Lớp gọi API bị thay bằng bản giả.** Điều cần kiểm ở đây là màn hình dựng đúng từ dữ liệu
 * máy chủ trả về và gọi đúng đường khi người dùng bấm — phần quyền có đúng hay không đã được
 * kiểm ở phía máy chủ (`crates/server/tests/sharing_api.rs`), chạy trên PostgreSQL thật.
 *
 * Một điểm cố tình kiểm: sau mỗi thao tác đổi quyền, màn hình phải **đọc lại từ máy chủ** chứ
 * không tự sửa danh sách trong tay. Quyền thừa hưởng theo cây trang, nên kết quả của một lần
 * cấp quyền không suy ra được ở phía trình duyệt.
 *
 * Mọi truy vấn theo vai trò đều kèm `hidden: true`: hộp thoại dựng trên `<dialog>`, mà jsdom
 * chưa có `showModal`, nên thẻ không mang thuộc tính `open` và cả ruột nó nằm ngoài cây trợ
 * năng. Trong trình duyệt thật thì hộp mở bình thường.
 */

const permissions = vi.hoisted(() => vi.fn());
const members = vi.hoisted(() => vi.fn());
const grant = vi.hoisted(() => vi.fn());
const revoke = vi.hoisted(() => vi.fn());
const setInheritance = vi.hoisted(() => vi.fn());
const me = vi.hoisted(() => vi.fn());
const pageInvitations = vi.hoisted(() => vi.fn());
const inviteToPage = vi.hoisted(() => vi.fn());
const revokeInvitation = vi.hoisted(() => vi.fn());

vi.mock("../api", () => ({
  api: { permissions, members, grant, revoke, setInheritance, me, pageInvitations, inviteToPage, revokeInvitation },
}));

// Phần xuất bản công khai có bài kiểm riêng (publishSection.test.tsx); ở đây chỉ kiểm quyền.
vi.mock("./PublishSection", () => ({ PublishSection: () => null }));

const INHERITING: PagePermissions = {
  inherit: true,
  grants: [{ id: 1, subject: "dev:chủ", role: "owner" }],
};

const TEAM: WorkspaceMember[] = [
  { id: 1, subject: "dev:chủ", role: "member" },
  { id: 2, subject: "dev:quản trị", role: "admin" },
  { id: 3, subject: "dev:thành viên", role: "member" },
];

function mount() {
  const onChanged = vi.fn();
  render(
    <SharePanel page={2} workspace={1} onClose={() => {}} onChanged={onChanged} />,
  );
  return onChanged;
}

describe("Màn hình chia sẻ trang", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    permissions.mockResolvedValue(INHERITING);
    members.mockResolvedValue(TEAM);
    pageInvitations.mockResolvedValue([]);
    grant.mockResolvedValue(undefined);
    revoke.mockResolvedValue(undefined);
    setInheritance.mockResolvedValue({ inherit: false });
    // Người đang mở màn hình là "chủ" (id 1).
    me.mockResolvedValue({ id: 1 });
  });

  it("noi_ro_trang_dang_thua_huong_hay_dat_rieng", async () => {
    mount();
    expect(await screen.findByText(/đang thừa hưởng quyền từ trang cha/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Đặt quyền riêng cho trang này", hidden: true })).toBeTruthy();
  });

  it("hien_ten_nguoi_khong_hien_tien_to_cua_tang_xac_thuc", async () => {
    mount();
    // Người dùng không cần biết `dev:` là gì; đó là chi tiết của tầng đăng nhập.
    // Dòng này là chính người đang xem nên kèm "(bạn)"; điều cần giữ là không lộ tiền tố `dev:`.
    expect(await screen.findByText("chủ (bạn)")).toBeTruthy();
    expect(screen.queryByText(/dev:/)).toBeNull();
  });

  it("chi_moi_duoc_nguoi_chua_co_quyen_rieng", async () => {
    mount();
    const picker = await screen.findByLabelText("Chọn người trong không gian");
    const names = Array.from(picker.querySelectorAll("option")).map((o) => o.textContent);
    // "chủ" đã có quyền chủ sẵn nên không xuất hiện lại trong danh sách mời.
    expect(names).toEqual(["— chọn người —", "quản trị", "thành viên"]);
  });

  it("cat_thua_huong_bao_ro_la_khong_ai_mat_quyen", async () => {
    const onChanged = mount();
    permissions.mockResolvedValue({
      inherit: false,
      grants: [
        { id: 1, subject: "dev:chủ", role: "owner" },
        { id: 3, subject: "dev:thành viên", role: "editor" },
      ],
    });
    fireEvent.click(await screen.findByRole("button", { name: "Đặt quyền riêng cho trang này", hidden: true }));

    await waitFor(() => expect(setInheritance).toHaveBeenCalledWith(2, false));
    await waitFor(() =>
      expect(onChanged).toHaveBeenCalledWith(
        "Đã đặt quyền riêng cho trang. Những người đang có quyền vẫn giữ nguyên quyền.",
      ),
    );
    // Đọc lại từ máy chủ, không tự đoán: lần đầu khi mở, lần hai sau thao tác.
    expect(permissions).toHaveBeenCalledTimes(2);
    expect(await screen.findByText("thành viên")).toBeTruthy();
  });

  it("chia_se_cho_mot_nguoi_goi_dung_vai_tro_da_chon", async () => {
    mount();
    fireEvent.change(await screen.findByLabelText("Chọn người trong không gian"), {
      target: { value: "3" },
    });
    fireEvent.change(screen.getByLabelText("Vai trò sẽ cấp"), { target: { value: "editor" } });
    fireEvent.click(screen.getByRole("button", { name: "Chia sẻ", hidden: true }));

    await waitFor(() => expect(grant).toHaveBeenCalledWith(2, 3, "editor"));
  });

  it("dong_cua_chinh_minh_khong_co_nut_doi_hay_thu_quyen", async () => {
    // Lỗi đã gặp: màn hình bày ô đổi vai trò và nút thu quyền cho chính người đang xem, máy chủ
    // từ chối (đúng, để chủ trang không tự khoá mình ra ngoài) và hiện "Dữ liệu không hợp lệ".
    permissions.mockResolvedValue({
      inherit: true,
      grants: [
        { id: 1, subject: "dev:chủ", role: "owner" },
        { id: 3, subject: "dev:thành viên", role: "editor" },
      ],
    });
    mount();
    expect(await screen.findByText("chủ (bạn)")).toBeTruthy();
    expect(screen.queryByLabelText("Vai trò của chủ")).toBeNull();
    // Người khác vẫn đổi và thu quyền được bình thường.
    expect(screen.getByLabelText("Vai trò của thành viên")).toBeTruthy();
    expect(screen.getAllByRole("button", { name: "Thu quyền", hidden: true })).toHaveLength(1);
  });

  it("khong_moi_chinh_minh_khi_minh_chi_co_quyen_nho_trang_cha", async () => {
    // Trang đang thừa hưởng: "chủ" có quyền nhờ trang cha nên không nằm trong danh sách cấp
    // riêng. Không được để "chủ" lọt vào ô mời — chia sẻ cho chính mình sẽ bị từ chối.
    permissions.mockResolvedValue({ inherit: true, grants: [] });
    mount();
    const picker = await screen.findByLabelText("Chọn người trong không gian");
    const names = Array.from(picker.querySelectorAll("option")).map((o) => o.textContent);
    expect(names).toEqual(["— chọn người —", "quản trị", "thành viên"]);
  });

  it("hien_nguyen_cau_tu_choi_cua_may_chu", async () => {
    permissions.mockRejectedValue(new Error("Không đủ quyền"));
    mount();
    expect(await screen.findByText("Không đủ quyền")).toBeTruthy();
  });

  it("moi_nguoi_ngoai_qua_email_voi_quyen_chi_xem_va_hien_loi_moi_dang_cho", async () => {
    inviteToPage.mockResolvedValue({ status: "invited", invitation: { id: 9 } });
    const onChanged = mount();
    fireEvent.change(await screen.findByLabelText("Email người nhận"), { target: { value: "binh@vnu.edu.vn" } });
    expect((screen.getByLabelText("Quyền cho người nhận") as HTMLSelectElement).value).toBe("viewer");
    pageInvitations.mockResolvedValue([
      { id: 9, subject: "binh@vnu.edu.vn", page_role: "viewer", workspace_id: 1, workspace_name: "N", workspace_role: "member", page_id: 2, page_title: "T", invited_by: "dev:chủ", created_at: "" },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Mời", hidden: true }));
    await waitFor(() => expect(inviteToPage).toHaveBeenCalledWith(2, "binh@vnu.edu.vn", "viewer"));
    await waitFor(() => expect(onChanged).toHaveBeenCalledWith(expect.stringMatching(/Đã gửi lời mời tới binh@vnu.edu.vn/)));
    expect(await screen.findByText(/Chờ chấp nhận · Chỉ xem/)).toBeTruthy();
  });

  it("ten_quyen_theo_kieu_chi_xem_binh_luan_toan_quyen", async () => {
    mount();
    const picker = (await screen.findByLabelText("Quyền cho người nhận")) as HTMLSelectElement;
    expect([...picker.options].map((option) => option.textContent)).toEqual(["Chỉ xem", "Bình luận", "Chỉnh sửa", "Toàn quyền"]);
  });
});
