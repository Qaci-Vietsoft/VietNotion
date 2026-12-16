import { act, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { SignedOut } from "./Landing";

afterEach(() => {
  window.location.hash = "";
});

it("chưa đăng nhập thì mở trang giới thiệu, có nút dùng thử và nút đăng nhập", () => {
  window.location.hash = "";
  render(<SignedOut onSignedIn={() => {}} />);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Sổ tay chung của cả công ty");
  for (const link of screen.getAllByRole("link", { name: "Dùng miễn phí" })) expect(link.getAttribute("href")).toBe("#/dang-ky");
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
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Sổ tay chung của cả công ty");
});
