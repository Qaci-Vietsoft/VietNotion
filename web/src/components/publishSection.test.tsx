import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { PiiFinding, Publication, PublicationAccess, PublishResult } from "../api";
import { PublishSection } from "./PublishSection";

let current: Publication = { published: false };
let outcome: (allow: boolean) => PublishResult = () => ({ ok: true, publication: { published: true, url: "/api/public/abc", token: "abc" } });
const publishCalls: boolean[] = [];
let unpublished = 0;
const accessCalls: PublicationAccess[] = [];

vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    publication: () => Promise.resolve(current),
    publish: (_page: number, allow = false) => {
      publishCalls.push(allow);
      const result = outcome(allow);
      if (result.ok) current = result.publication;
      return Promise.resolve(result);
    },
    setPublicationAccess: (_page: number, access: PublicationAccess) => {
      accessCalls.push(access);
      current = {
        ...current,
        has_password: "password" in access ? access.password != null : current.has_password,
        expires_on: "expires_on" in access ? (access.expires_on ?? null) : current.expires_on,
      };
      return Promise.resolve(current);
    },
    unpublish: () => {
      unpublished += 1;
      current = { published: false };
      return Promise.resolve(current);
    },
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

beforeEach(() => {
  current = { published: false };
  publishCalls.length = 0;
  unpublished = 0;
  accessCalls.length = 0;
});
afterEach(cleanup);

const phone: PiiFinding = { kind: "Số điện thoại", count: 2, examples: ["09******78"] };

describe("Xuất bản ra web", () => {
  it("trang sạch: xuất bản một lần là có liên kết công khai và nút gỡ", async () => {
    render(<PublishSection page={1} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByText("Xuất bản ra web", { selector: "button" }));
    await screen.findByText(/Đang công khai/);
    expect(screen.getByRole("link").getAttribute("href")).toContain("/api/public/abc");
    expect(publishCalls).toEqual([false]);
    fireEvent.click(screen.getByText("Gỡ xuất bản"));
    await screen.findByText("Xuất bản ra web", { selector: "button" });
    expect(unpublished).toBe(1);
  });

  it("có thông tin cá nhân: hiện cảnh báo với mẫu đã che, chưa xuất bản cho tới khi xác nhận", async () => {
    outcome = (allow) =>
      allow ? { ok: true, publication: { published: true, url: "/api/public/abc", pii_acknowledged: true } } : { ok: false, findings: [phone] };
    render(<PublishSection page={1} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByText("Xuất bản ra web", { selector: "button" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Số điện thoại × 2");
    expect(alert.textContent).toContain("09******78");
    expect(screen.queryByRole("link")).toBeNull();
    fireEvent.click(screen.getByText("Vẫn xuất bản"));
    await waitFor(() => expect(publishCalls).toEqual([false, true]));
    await screen.findByText(/đã xác nhận có thông tin cá nhân/);
  });

  it("Quay lại sửa trang bỏ cảnh báo mà không xuất bản", async () => {
    outcome = () => ({ ok: false, findings: [phone] });
    render(<PublishSection page={1} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByText("Xuất bản ra web", { selector: "button" }));
    fireEvent.click(await screen.findByText("Quay lại sửa trang"));
    await screen.findByText("Xuất bản ra web", { selector: "button" });
    expect(publishCalls).toEqual([false]);
  });

  it("đặt rồi bỏ mật khẩu và ngày hết hạn ngay trong phần xuất bản", async () => {
    current = { published: true, url: "/api/public/abc", token: "abc", has_password: false, expires_on: null };
    render(<PublishSection page={1} onChanged={vi.fn()} />);
    await screen.findByText(/Chưa đặt mật khẩu/);
    expect((screen.getByText("Đặt mật khẩu") as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(/^Mật khẩu/), { target: { value: "bi-mat-123" } });
    fireEvent.click(screen.getByText("Đặt mật khẩu"));
    await screen.findByText(/Đang có mật khẩu/);
    fireEvent.change(screen.getByLabelText(/Hết hạn vào ngày/), { target: { value: "2999-12-31" } });
    fireEvent.click(screen.getByText("Đặt ngày hết hạn"));
    await screen.findByText(/đến hết ngày 2999-12-31/);
    fireEvent.click(screen.getByText("Bỏ mật khẩu"));
    await screen.findByText(/Chưa đặt mật khẩu/);
    fireEvent.click(screen.getByText("Bỏ ngày hết hạn"));
    await screen.findByText(/Chưa đặt ngày hết hạn/);
    expect(accessCalls).toEqual([
      { password: "bi-mat-123" },
      { expires_on: "2999-12-31" },
      { password: null },
      { expires_on: null },
    ]);
  });

  it("liên kết đã quá hạn được báo rõ cho chủ trang", async () => {
    current = { published: true, url: "/api/public/abc", has_password: true, expires_on: "2026-01-01", expired: true };
    render(<PublishSection page={1} onChanged={vi.fn()} />);
    await screen.findByText(/đã hết hạn \(hết ngày 2026-01-01\)/);
  });
});
