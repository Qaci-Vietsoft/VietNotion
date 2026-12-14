import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ApprovalItem, ApprovalState } from "../api";
import { ApprovalPanel } from "./ApprovalPanel";

const pending: ApprovalItem = {
  id: 1, status: "pending", reason: null, requested_by: 2, requested_by_name: "Bình", reviewer: 7, reviewer_name: "Chi",
  requested_at: "2026-12-14T10:00:00Z", decided_at: null,
};
let state: ApprovalState = { signature: "v1", current: pending, history: [pending], approved_and_unchanged: false };
let myId = 7;
let decideResult: { ok: true } | { ok: false; signature: string } = { ok: true };
const decisions: Array<[string, string, string]> = [];
const submitted: number[] = [];

vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    approval: () => Promise.resolve(state),
    me: () => Promise.resolve({ id: myId }),
    members: () => Promise.resolve([{ id: 2, subject: "dev:Bình", role: "member" }, { id: 7, subject: "dev:Chi", role: "member" }, { id: 9, subject: "dev:Dũng", role: "member" }]),
    decideApproval: (_p: number, decision: string, reason: string, signature: string) => {
      decisions.push([decision, reason, signature]);
      if (decideResult.ok) state = { ...state, current: null };
      return Promise.resolve(decideResult);
    },
    submitApproval: (_p: number, reviewer: number) => {
      submitted.push(reviewer);
      return Promise.resolve({ status: "pending" });
    },
    cancelApproval: () => Promise.resolve({ status: "cancelled" }),
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

beforeEach(() => {
  state = { signature: "v1", current: pending, history: [pending], approved_and_unchanged: false };
  myId = 7;
  decideResult = { ok: true };
  decisions.length = 0;
  submitted.length = 0;
});
afterEach(cleanup);

const mount = (canEdit = false) => render(<ApprovalPanel page={1} workspace={1} canEdit={canEdit} onClose={vi.fn()} onChanged={vi.fn()} />);

describe("Duyệt tài liệu", () => {
  it("người duyệt thấy Đồng ý / Trả lại; trả lại cần lý do; quyết định gửi kèm mã bản đã xem", async () => {
    mount();
    const returnButton = await screen.findByText("Trả lại", { selector: "button" });
    expect((returnButton as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Lý do trả lại"), { target: { value: "Thiếu phạm vi" } });
    expect((returnButton as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(returnButton);
    await waitFor(() => expect(decisions).toEqual([["return", "Thiếu phạm vi", "v1"]]));
  });

  it("trang bị sửa sau khi mở: báo phải đọc lại, nạp bản mới, không coi là đã quyết", async () => {
    decideResult = { ok: false, signature: "v2" };
    mount();
    fireEvent.click(await screen.findByText("Đồng ý"));
    await screen.findByText(/vừa được sửa sau khi bạn mở/);
    expect(screen.queryByText("Đã đồng ý.")).toBeNull();
  });

  it("người không phải người duyệt không có nút quyết định", async () => {
    myId = 2;
    mount(true);
    await screen.findByText("Rút yêu cầu");
    expect(screen.queryByText("Đồng ý")).toBeNull();
    expect(screen.getByText("Rút yêu cầu")).toBeTruthy();
  });

  it("gửi duyệt: chọn người khác mình rồi gửi", async () => {
    state = { signature: "v1", current: null, history: [], approved_and_unchanged: false };
    myId = 2;
    mount(true);
    const select = await screen.findByLabelText("Người duyệt");
    // Danh sách không có chính mình.
    expect(Array.from((select as HTMLSelectElement).options).map((o) => o.text)).toEqual(["Chọn người duyệt…", "Chi", "Dũng"]);
    fireEvent.change(select, { target: { value: "9" } });
    fireEvent.click(screen.getByText("Gửi duyệt", { selector: "button" }));
    await waitFor(() => expect(submitted).toEqual([9]));
  });
});
