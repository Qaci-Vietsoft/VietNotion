import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import * as apiModule from "../api";
import { AuditPanel } from "./AuditPanel";

// Funktion thường, không phải vi.fn: vi.fn theo dõi kết quả bất đồng bộ nên một lời hứa bị từ chối
// thành "unhandled rejection" dù component đã bắt lỗi.
type Reply = Promise<{ events: apiModule.AuditEvent[]; next_before: number | null }>;
let replies: Array<() => Reply> = [];
let fallback: () => Reply = () => Promise.resolve({ events: [], next_before: null });
const calls: unknown[][] = [];
const audit = (...args: unknown[]): Reply => {
  calls.push(args);
  return (replies.shift() ?? fallback)();
};
vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (key === "audit" ? audit : (real.api as never)[key]) }) };
});

const event = (id: number, extra: Partial<apiModule.AuditEvent> = {}): apiModule.AuditEvent => ({
  id, page_id: 7, page_title: "Kế hoạch Q1", actor_id: 2, actor: "Bình", action: "view", detail: {}, at: "2026-12-14T10:00:00Z", ...extra,
});

beforeEach(() => {
  replies = [];
  calls.length = 0;
});
afterEach(cleanup);

describe("Nhật ký kiểm toán", () => {
  it("hiện ai làm gì với trang nào, và bấm tên trang thì mở trang", async () => {
    fallback = () =>
      Promise.resolve({
        events: [event(3, { action: "share", detail: { change: "grant", user: 3 } }), event(2, { action: "export", detail: { format: "pdf" } }), event(1)],
        next_before: null,
      });
    const onOpen = vi.fn();
    render(<AuditPanel workspace={1} workspaceName="Nhóm" onOpen={onOpen} onClose={vi.fn()} />);
    await screen.findByText("cấp quyền");
    expect(screen.getByText("xuất (pdf)")).toBeTruthy();
    expect(screen.getAllByText("Bình")).toHaveLength(3);
    fireEvent.click(screen.getAllByText("Kế hoạch Q1")[0]);
    expect(onOpen).toHaveBeenCalledWith(7);
  });

  it("lọc theo hành động gọi lại máy chủ với đúng bộ lọc, và có nút Xem thêm khi còn trang sau", async () => {
    fallback = () => Promise.resolve({ events: [event(5)], next_before: 5 });
    render(<AuditPanel workspace={1} workspaceName="Nhóm" onOpen={vi.fn()} onClose={vi.fn()} />);
    await screen.findByText("Xem thêm");
    replies = [() => Promise.resolve({ events: [event(2, { action: "trash" })], next_before: null })];
    fireEvent.change(screen.getByLabelText("Lọc theo hành động"), { target: { value: "trash" } });
    await waitFor(() => expect(calls.at(-1)).toEqual([1, { action: "trash" }]));
    await waitFor(() => expect(within(document.querySelector("table") as HTMLElement).getByText("bỏ vào thùng rác")).toBeTruthy());
    expect(screen.queryByText("Xem thêm")).toBeNull();
  });

  it("người không phải quản trị thấy lý do từ máy chủ, không thấy sự kiện nào", async () => {
    fallback = () => Promise.reject(new Error("Không đủ quyền"));
    render(<AuditPanel workspace={1} workspaceName="Nhóm" onOpen={vi.fn()} onClose={vi.fn()} />);
    expect(await screen.findByText("Không đủ quyền")).toBeTruthy();
    expect(document.querySelector("table")).toBeNull();
  });
});
