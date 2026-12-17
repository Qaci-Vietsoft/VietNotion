import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ChatReply, ChatScope } from "../api";
import { ChatPanel } from "./ChatPanel";

/**
 * Khung chat AI, phần xin quyền: mặc định chỉ đọc trang đang mở, muốn đọc rộng hơn phải hỏi.
 *
 * Lớp gọi API là bản giả; quyền thật (không đọc trang ngoài quyền, che định danh) đã được kiểm ở
 * phía máy chủ trên PostgreSQL thật (`crates/server/tests/assistant_chat.rs`). Ở đây kiểm điều
 * chỉ giao diện quyết định: **khi nào được tự đọc rộng ra và khi nào phải hỏi**.
 */

const chat = vi.hoisted(() => vi.fn());
const aiStatus = vi.hoisted(() => vi.fn());
const aiWarmup = vi.hoisted(() => vi.fn());
vi.mock("../api", () => ({ api: { chat, aiStatus, aiWarmup } }));

function reply(scope: ChatScope, overrides: Partial<ChatReply> = {}): ChatReply {
  return {
    answer: "Không tìm thấy thông tin để trả lời trong phạm vi được phép.",
    scope,
    found: false,
    suggest_scope: scope === "page" ? "workspace" : scope === "workspace" ? "all" : null,
    sources: [],
    results: [],
    prompt_sent: "Câu hỏi: …",
    ...overrides,
  };
}

const FOUND: ChatReply = {
  answer: "Theo các trang trong phạm vi được phép:\n- Quý 1: chia sẻ quyền [2]",
  scope: "all",
  found: true,
  suggest_scope: null,
  sources: [
    { n: 1, page_id: 1, title: "Quy trình nghỉ phép", workspace_id: 1, workspace: "Công ty" },
    { n: 2, page_id: 5, title: "Lộ trình sản phẩm", workspace_id: 2, workspace: "Nhóm sản phẩm" },
  ],
  results: [
    {
      page_id: 5,
      title: "Lộ trình sản phẩm",
      workspace_id: 2,
      workspace: "Nhóm sản phẩm",
      score: 3.2,
      passages: [
        // "- Quý 1: chia sẻ quyền": dấu gạch đầu dòng không hiện, vị trí tô vẫn đúng chữ.
        { block_id: 41, text: "- Quý 1: chia sẻ quyền", score: 3, marks: [[2, 5], [9, 13], [14, 16]] },
      ],
    },
  ],
  prompt_sent: "Câu hỏi: …",
};

function mount(props: Partial<Parameters<typeof ChatPanel>[0]> = {}) {
  const onOpen = vi.fn();
  const view = render(
    <ChatPanel
      workspace={1}
      workspaceName="Công ty"
      page={10}
      pageTitle="Quy trình nghỉ phép"
      onOpen={onOpen}
      onClose={() => {}}
      {...props}
    />,
  );
  return { onOpen, view };
}

function ask(text: string) {
  fireEvent.change(screen.getByLabelText("Câu hỏi"), { target: { value: text } });
  fireEvent.click(screen.getByRole("button", { name: "Gửi" }));
}

describe("Khung chat AI — xin quyền trước khi đọc rộng hơn", () => {
  beforeEach(() => {
    chat.mockReset();
    // Mặc định: mô hình chạy thử, khung chỉ hiện đoạn tìm được như trước.
    aiStatus.mockResolvedValue({ kind: "fake", ready: true });
    aiWarmup.mockResolvedValue({ started: false });
  });

  it("mac_dinh_chi_doc_trang_dang_mo", async () => {
    chat.mockResolvedValue(reply("page"));
    mount();
    ask("Lộ trình quý 1?");
    await waitFor(() => expect(chat).toHaveBeenCalledTimes(1));
    expect(chat).toHaveBeenCalledWith(expect.objectContaining({ scope: "page", page: 10 }));
  });

  it("khong_tim_thay_thi_hoi_chu_khong_tu_doc_rong_ra", async () => {
    chat.mockResolvedValue(reply("page"));
    mount();
    ask("Lộ trình quý 1?");
    expect(await screen.findByRole("group", { name: "Xin phép đọc rộng hơn" })).toBeTruthy();
    expect(screen.getByText("không gian “Công ty”")).toBeTruthy();
    // Chưa ai bấm cho phép: chỉ đúng một lần gọi, ở phạm vi trang.
    expect(chat).toHaveBeenCalledTimes(1);
  });

  it("cho_phep_lan_nay_chi_doc_rong_mot_lan", async () => {
    chat.mockResolvedValueOnce(reply("page")).mockResolvedValueOnce(reply("workspace", { suggest_scope: null }));
    mount();
    ask("Lộ trình quý 1?");
    fireEvent.click(await screen.findByRole("button", { name: "Cho phép lần này" }));
    await waitFor(() => expect(chat).toHaveBeenCalledTimes(2));
    expect(chat.mock.calls[1][0]).toMatchObject({ scope: "workspace", workspace: 1 });
    // Phạm vi cho câu sau vẫn là trang.
    expect((screen.getByLabelText("Phạm vi được đọc") as HTMLSelectElement).value).toBe("page");
  });

  it("luon_cho_phep_thi_lan_sau_khong_hoi_lai_o_muc_do", async () => {
    chat
      .mockResolvedValueOnce(reply("page"))
      .mockResolvedValueOnce(reply("workspace", { suggest_scope: null, found: true, answer: "Có [1]" }))
      .mockResolvedValueOnce(reply("page"))
      .mockResolvedValueOnce(reply("workspace", { suggest_scope: null, found: true, answer: "Có [1]" }));
    mount();
    ask("câu một");
    fireEvent.click(await screen.findByRole("button", { name: "Luôn cho phép trong cuộc trò chuyện" }));
    await waitFor(() => expect(chat).toHaveBeenCalledTimes(2));
    expect((screen.getByLabelText("Phạm vi được đọc") as HTMLSelectElement).value).toBe("workspace");
    // Chuyển về trang rồi hỏi tiếp: đã được cho phép đọc không gian nên tự đọc rộng ra, không hỏi.
    fireEvent.change(screen.getByLabelText("Phạm vi được đọc"), { target: { value: "page" } });
    ask("câu hai");
    await waitFor(() => expect(chat).toHaveBeenCalledTimes(4));
    expect(chat.mock.calls[3][0]).toMatchObject({ scope: "workspace" });
    expect(screen.getAllByRole("group", { name: "Xin phép đọc rộng hơn" })).toHaveLength(1);
  });

  it("chon_pham_vi_rong_hon_bang_tay_cung_phai_hoi", async () => {
    mount();
    fireEvent.change(screen.getByLabelText("Phạm vi được đọc"), { target: { value: "all" } });
    expect(await screen.findByRole("group", { name: "Xin phép đọc rộng hơn" })).toBeTruthy();
    expect((screen.getByLabelText("Phạm vi được đọc") as HTMLSelectElement).value).toBe("page");
    fireEvent.click(screen.getByRole("button", { name: "Cho phép" }));
    expect((screen.getByLabelText("Phạm vi được đọc") as HTMLSelectElement).value).toBe("all");
  });

  it("doi_khong_gian_khong_sua_lai_tin_nhan_cu", async () => {
    // Lỗi đã gặp: thẻ xin quyền cũ tự đổi chữ sang tên không gian mới sau khi chuyển không gian.
    chat.mockResolvedValue(reply("page"));
    const { view } = mount();
    ask("Lộ trình quý 1?");
    await screen.findByText("không gian “Công ty”");
    view.rerender(
      <ChatPanel workspace={2} workspaceName="Nhóm sản phẩm" page={5} pageTitle="Lộ trình"
        onOpen={() => {}} onClose={() => {}} />,
    );
    expect(screen.getByText("không gian “Công ty”")).toBeTruthy();
    expect(screen.getByText("Đã đọc: Trang “Quy trình nghỉ phép”")).toBeTruthy();
  });

  it("hien_doan_tim_duoc_to_dam_va_mo_dung_doan", async () => {
    chat.mockResolvedValue(FOUND);
    const { onOpen } = mount();
    ask("Lộ trình quý 1?");
    const results = await screen.findByLabelText("Kết quả tìm được");
    expect(screen.getByText("Tìm thấy 1 đoạn trong 1 trang")).toBeTruthy();
    expect(results.textContent).toContain("Lộ trình sản phẩm");
    // Tên không gian chỉ hiện khi đọc mọi không gian.
    expect(results.textContent).toContain("Nhóm sản phẩm");
    const passage = screen.getByTitle("Mở trang tại đoạn này");
    expect(passage.textContent).toBe("Quý 1: chia sẻ quyền");
    expect([...passage.querySelectorAll("mark")].map((m) => m.textContent)).toEqual(["Quý", "chia", "sẻ"]);
    // Câu trả lời của mô hình không hiện nữa.
    expect(screen.queryByText(/Theo các trang trong phạm vi/)).toBeNull();
    fireEvent.click(passage);
    expect(onOpen).toHaveBeenCalledWith(5, 2, 41);
    fireEvent.click(screen.getByRole("button", { name: /Lộ trình sản phẩm/ }));
    expect(onOpen).toHaveBeenLastCalledWith(5, 2, null);
  });

  it("khong_co_doan_nao_thi_bao_ro", async () => {
    chat.mockResolvedValue(reply("all", { suggest_scope: null }));
    mount();
    ask("abc");
    expect(await screen.findByText("Không tìm thấy đoạn nào khớp câu hỏi trong phạm vi này.")).toBeTruthy();
  });

  it("mo_hinh_that_hien_cau_tra_loi_kem_so_nguon_bam_duoc", async () => {
    aiStatus.mockResolvedValue({ kind: "model", model: "gemma3:4b", ready: true });
    chat.mockResolvedValue(FOUND);
    const { onOpen } = mount({ page: null });
    expect(await screen.findByText("Gemma 3 4B · sẵn sàng")).toBeTruthy();
    ask("quý 1 chia sẻ quyền");
    expect(await screen.findByText(/Trả lời \(Gemma 3 4B/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "[2]" }));
    expect(onOpen).toHaveBeenCalledWith(5, 2);
    expect(aiWarmup).toHaveBeenCalled();
  });

  it("cong_cu_dong_lenh_da_dang_nhap_tra_loi_bang_tai_khoan_tren_may", async () => {
    aiStatus.mockResolvedValue({ kind: "model", model: "Claude Code", ready: true, cli: "claude", signed_in: true, login: "claude auth login" });
    chat.mockResolvedValue(FOUND);
    mount({ page: null });
    expect(await screen.findByText("Claude Code · tài khoản trên máy")).toBeTruthy();
    ask("quý 1 chia sẻ quyền");
    expect(await screen.findByText(/Trả lời \(Claude Code/)).toBeTruthy();
  });

  it("cong_cu_dong_lenh_chua_dang_nhap_chi_lenh_dang_nhap", async () => {
    aiStatus.mockResolvedValue({ kind: "model", model: "Codex", ready: false, cli: "codex", signed_in: false, login: "codex login" });
    mount({ page: null });
    const badge = await screen.findByText("Codex · chưa đăng nhập trên máy chủ");
    expect(badge.getAttribute("title")).toBe("Trên máy chủ, chạy: codex login");
  });

  it("rao_chan_dau_ra_bao_da_an_va_cho_xem_van_ban_da_gui", async () => {
    chat.mockResolvedValue({
      ...FOUND,
      prompt_sent: "Câu hỏi: cccd của [TEN_1]\nAnh [TEN_1] (CCCD [CCCD_1])",
      guardrail: { withheld: ["Số căn cước công dân", "Số điện thoại"], asked: ["Số căn cước công dân"] },
    });
    mount();
    ask("cccd của Nguyễn Văn An?");
    expect(
      await screen.findByText(/Đã ẩn bớt số căn cước công dân và số điện thoại theo chính sách bảo vệ dữ liệu cá nhân/),
    ).toBeTruthy();
    const sent = screen.getByText("Văn bản đã gửi cho mô hình (đã che định danh)");
    fireEvent.click(sent);
    expect(screen.getByText(/Anh \[TEN_1\] \(CCCD \[CCCD_1\]\)/)).toBeTruthy();
  });

  it("khong_che_gi_thi_khong_hien_dong_bao", async () => {
    chat.mockResolvedValue({ ...FOUND, guardrail: { withheld: [], asked: [] } });
    mount();
    ask("Lộ trình quý 1?");
    await screen.findByLabelText("Kết quả tìm được");
    expect(screen.queryByText(/Đã ẩn bớt/)).toBeNull();
  });
});
