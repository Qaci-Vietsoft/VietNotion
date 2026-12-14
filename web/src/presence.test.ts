import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { othersFrom, usePresence } from "./presence";

/** Ai đang xem: chỉ nghe kênh thời gian thực, không bao giờ gửi gì lên. */

class FakeSocket {
  static all: FakeSocket[] = [];
  sent: unknown[] = [];
  onmessage: ((event: { data: string }) => void) | null = null;
  onclose: ((event: { code: number }) => void) | null = null;
  constructor(readonly url: string) {
    FakeSocket.all.push(this);
  }
  send(data: unknown) {
    this.sent.push(data);
  }
  close() {}
  emit(message: unknown) {
    this.onmessage?.({ data: JSON.stringify(message) });
  }
}

beforeEach(() => {
  FakeSocket.all = [];
  vi.stubGlobal("WebSocket", FakeSocket);
  window.localStorage.setItem("vietnotion.token", "abc");
});
afterEach(() => vi.unstubAllGlobals());

it("bo_chinh_minh_va_gop_nhieu_tab_cua_mot_nguoi", () => {
  expect(
    othersFrom(
      [
        { user_id: 1, name: "dev:An" },
        { user_id: 2, name: "dev:Bình" },
        { user_id: 2, name: "dev:Bình" },
      ],
      1,
    ),
  ).toEqual([{ user_id: 2, name: "Bình" }]);
});

it("chi_nghe_khong_gui_va_mat_quyen_thi_khong_noi_lai", () => {
  vi.useFakeTimers();
  const { result } = renderHook(() => usePresence(7));
  const socket = FakeSocket.all[0];
  expect(socket.url).toContain("/api/pages/7/collab/ws?token=abc");
  act(() => {
    socket.emit({ type: "sync", user_id: 1, update: "" });
    socket.emit({ type: "presence", users: [{ user_id: 1, name: "dev:An" }, { user_id: 3, name: "dev:Chi" }] });
  });
  expect(result.current).toEqual([{ user_id: 3, name: "Chi" }]);
  expect(socket.sent).toEqual([]);

  act(() => socket.onclose?.({ code: 4403 }));
  expect(result.current).toEqual([]);
  act(() => vi.advanceTimersByTime(60_000));
  expect(FakeSocket.all).toHaveLength(1);
  vi.useRealTimers();
});
