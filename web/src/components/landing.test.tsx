import { act, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { SignedOut } from "./Landing";

// Màn viết thử dựng trình soạn thảo thật; ở đây chỉ kiểm việc chuyển màn.
vi.mock("./GuestNote", () => ({ GuestNote: () => <h1>Màn viết thử</h1> }));

afterEach(() => {
  window.location.hash = "";
  window.sessionStorage.clear();
});

it("chưa đăng nhập thì mở trang giới thiệu, có nút dùng thử và nút đăng nhập", () => {
  window.location.hash = "";
  render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Ghi chú tiếng Việt, trên máy tính và điện thoại");
  const tries = screen.getAllByRole("link", { name: "Viết thử ngay" });
  expect(tries.length).toBeGreaterThan(0);
  for (const link of tries) expect(link.getAttribute("href")).toBe("#/viet-thu");
  for (const link of screen.getAllByRole("link", { name: "Đăng nhập" })) expect(link.getAttribute("href")).toBe("#/dang-nhap");
});

it("trang giới thiệu không có bảng giá và không nhắc tính năng chưa có", () => {
  window.location.hash = "";
  const { container } = render(<SignedOut onSignedIn={() => {}} />);
  const text = container.textContent ?? "";
  expect(text).toContain("Miễn phí trong giai đoạn thử nghiệm");
  expect(text).not.toMatch(/bảng giá|đ\/tháng|VNĐ|\/người\/tháng/i);
  expect(text).not.toMatch(/ghi âm|chuyển giọng nói|sticky|thời gian thực|ứng dụng điện thoại|app điện thoại/i);
});

it("#/dang-nhap là trang đăng nhập riêng, có đường về trang chủ", () => {
  window.location.hash = "#/dang-nhap";
  render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getByText("Đăng nhập để tiếp tục")).toBeTruthy();
  expect(screen.getByRole("link", { name: "← Trang chủ" }).getAttribute("href")).toBe("#/");
});

it("liên kết tới trang khi chưa đăng nhập thì vào thẳng trang đăng nhập", async () => {
  window.location.hash = "#/p/42";
  render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getByText("Đăng nhập để tiếp tục")).toBeTruthy();
  await act(async () => {
    window.location.hash = "#/";
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Ghi chú tiếng Việt, trên máy tính và điện thoại");
});

it("viet_thu_mo_man_ghi_chu_khong_can_dang_nhap", () => {
  window.location.hash = "#/viet-thu";
  render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Màn viết thử");
});

it("dang_co_ghi_chu_nhap_thi_nut_chinh_moi_viet_tiep_va_trang_dang_nhap_bao_se_luu", () => {
  window.sessionStorage.setItem("vietnotion.guestNote", JSON.stringify({ title: "Kế hoạch", doc: [], updatedAt: 1 }));
  window.location.hash = "";
  const { unmount } = render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getAllByRole("link", { name: "Tiếp tục ghi chú nháp" })[0].getAttribute("href")).toBe("#/viet-thu");
  unmount();
  window.location.hash = "#/dang-nhap";
  render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getByRole("note").textContent).toContain("Kế hoạch");
  expect(screen.getByRole("link", { name: "← Quay lại ghi chú nháp" }).getAttribute("href")).toBe("#/viet-thu");
});
