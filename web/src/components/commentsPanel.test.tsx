import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { PageComment } from "../api";
import { CommentsPanel } from "./CommentsPanel";

/**
 * Khung nhận xét: neo theo khối đang đặt con trỏ, nhắc tên bằng `@`, giải quyết / mở lại.
 *
 * API là bản giả; quyền (người xem không được viết, người được nhắc phải xem được trang) đã kiểm
 * trên PostgreSQL thật ở `crates/server/tests/comments_blocks.rs` và
 * `collaboration_comments_mentions.rs`. Ở đây kiểm điều giao diện quyết định.
 */

const fake = vi.hoisted(() => ({
  comments: vi.fn(),
  addComment: vi.fn(),
  resolveComment: vi.fn(),
  mentionCandidates: vi.fn(),
}));
vi.mock("../api", () => ({ api: fake }));

function comment(overrides: Partial<PageComment> = {}): PageComment {
  return {
    id: 1,
    author_id: 1,
    author_name: "An",
    created: "09:00 14/12",
    content: "Cần sửa số liệu @Bình",
    resolved: false,
    mentions: [2],
    block_id: 7,
    anchor_text: "## Doanh thu quý 1",
    anchor_lost: false,
    ...overrides,
  };
}

beforeEach(() => {
  for (const fn of Object.values(fake)) fn.mockReset();
  fake.comments.mockResolvedValue([comment()]);
  fake.addComment.mockResolvedValue({ id: 2 });
  fake.resolveComment.mockResolvedValue(undefined);
  fake.mentionCandidates.mockResolvedValue([{ id: 2, name: "dev:Bình" }]);
});

function mount(props: Partial<Parameters<typeof CommentsPanel>[0]> = {}) {
  const onChanged = vi.fn();
  render(
    <CommentsPanel
      page={10}
      canComment
      currentAnchor={() => ({ id: 7, text: "## Doanh thu quý 1" })}
      onClose={() => {}}
      onChanged={onChanged}
      {...props}
    />,
  );
  return { onChanged };
}

describe("khung nhận xét", () => {
  it("hien_doan_duoc_neo_va_to_dam_ten_duoc_nhac", async () => {
    mount();
    expect(await screen.findByRole("button", { name: "Doanh thu quý 1" })).toBeTruthy();
    expect(screen.getByText("@Bình").className).toBe("vn-mention");
  });

  it("gui_nhan_xet_neo_vao_khoi_dang_dat_con_tro_va_chi_giu_nguoi_con_duoc_nhac", async () => {
    mount();
    const box = await screen.findByLabelText("Viết nhận xét");
    fireEvent.focus(box);
    expect(screen.getByText(/Về đoạn: “Doanh thu quý 1”/)).toBeTruthy();

    fireEvent.change(box, { target: { value: "Xem lại @Bì" } });
    fireEvent.click(await screen.findByRole("option", { name: "@Bình" }));
    expect((box as HTMLTextAreaElement).value).toBe("Xem lại @Bình ");
    fireEvent.click(screen.getByRole("button", { name: "Gửi nhận xét" }));
    await waitFor(() =>
      expect(fake.addComment).toHaveBeenCalledWith(10, { content: "Xem lại @Bình", mentions: [2], block_id: 7 }),
    );

    // Đã chọn @Bình rồi xoá khỏi nội dung: không được gửi thông báo cho Bình nữa.
    fireEvent.change(box, { target: { value: "@Bì" } });
    fireEvent.click(await screen.findByRole("option", { name: "@Bình" }));
    fireEvent.change(box, { target: { value: "Thôi không nhắc ai" } });
    fireEvent.click(screen.getByRole("button", { name: "Gửi nhận xét" }));
    await waitFor(() => expect(fake.addComment).toHaveBeenLastCalledWith(10, { content: "Thôi không nhắc ai", mentions: [], block_id: 7 }));
  });

  it("con_tro_o_khoi_chua_luu_thi_nhan_xet_chung_cho_trang", async () => {
    mount({ currentAnchor: () => ({ id: null, text: "" }) });
    const box = await screen.findByLabelText("Viết nhận xét");
    fireEvent.focus(box);
    expect(screen.getByText("Nhận xét chung cho trang")).toBeTruthy();
    fireEvent.change(box, { target: { value: "Ổn" } });
    fireEvent.keyDown(box, { key: "Enter" });
    await waitFor(() => expect(fake.addComment).toHaveBeenCalledWith(10, { content: "Ổn", mentions: [] }));
  });

  it("giai_quyet_roi_doc_lai_va_bao_so_nhan_xet_con_mo", async () => {
    const { onChanged } = mount();
    await screen.findByText("Cần sửa số liệu");
    expect(onChanged).toHaveBeenLastCalledWith([expect.objectContaining({ id: 1 })]);
    fake.comments.mockResolvedValue([comment({ resolved: true })]);
    fireEvent.click(screen.getByRole("button", { name: "✓ Giải quyết" }));
    await waitFor(() => expect(fake.resolveComment).toHaveBeenCalledWith(10, 1, true));
    await waitFor(() => expect(onChanged).toHaveBeenLastCalledWith([]));
    expect(screen.getByRole("button", { name: "Mở lại" })).toBeTruthy();
  });

  it("nguoi_chi_xem_doc_duoc_nhung_khong_co_o_viet_va_nut_giai_quyet", async () => {
    mount({ canComment: false });
    await screen.findByText("Cần sửa số liệu");
    expect(screen.queryByLabelText("Viết nhận xét")).toBeNull();
    expect(screen.queryByRole("button", { name: "✓ Giải quyết" })).toBeNull();
    expect(screen.getByText(/chỉ có quyền xem/)).toBeTruthy();
  });

  it("doan_da_bi_xoa_thi_bao_ro_va_khong_cuon_toi", async () => {
    fake.comments.mockResolvedValue([comment({ block_id: null, anchor_lost: true })]);
    mount();
    const anchor = await screen.findByRole("button", { name: /Đoạn đã bị xoá/ });
    expect((anchor as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("gợi ý nhắc tên", () => {
  it("tra_loi_cu_ve_sau_khong_de_len_goi_y_moi", async () => {
    let late: (people: Array<{ id: number; name: string }>) => void = () => {};
    fake.mentionCandidates
      .mockImplementationOnce(() => new Promise((resolve) => (late = resolve)))
      .mockResolvedValueOnce([{ id: 1, name: "dev:An" }]);
    mount();
    const box = await screen.findByLabelText("Viết nhận xét");
    fireEvent.change(box, { target: { value: "@" } });
    fireEvent.change(box, { target: { value: "@A" } });
    await screen.findByRole("option", { name: "@An" });
    late([
      { id: 1, name: "dev:An" },
      { id: 2, name: "dev:Bình" },
    ]);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["@An"]);
  });
});
