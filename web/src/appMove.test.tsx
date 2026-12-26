import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "./App";
import * as apiModule from "./api";

/**
 * Kéo thả chuyển trang rất dễ nhầm tay, nên mỗi lần chuyển có băng "Hoàn tác" đưa trang về
 * đúng trang cha cũ.
 */

vi.mock("./api", async (original) => {
  const real = await original<typeof import("./api")>();
  return {
    ...real,
    storedToken: () => "tok",
    api: new Proxy(real.api, { get: (_t, key) => (mocked as Record<string, unknown>)[key as string] }),
  };
});

const mocked: Record<string, unknown> = {};

const pages = [
  { id: 1, parent_id: null, title: "Gốc A", depth: 1, role: "owner" },
  { id: 2, parent_id: 1, title: "Con", depth: 2, role: "owner" },
  { id: 3, parent_id: null, title: "Gốc B", depth: 1, role: "owner" },
];

beforeEach(() => {
  Object.assign(mocked, {
    me: vi.fn().mockResolvedValue({ id: 7 }),
    aiStatus: vi.fn().mockResolvedValue({ kind: "none", ready: false }),
    workspaces: vi.fn().mockResolvedValue([{ id: 1, name: "KG", role: "owner" }]),
    pendingApprovals: vi.fn().mockResolvedValue({ approvals: [] }),
    notifications: vi.fn().mockResolvedValue({ count: 0, unread: 0, notifications: [] }),
    members: vi.fn().mockResolvedValue({ members: [] }),
    rootPages: vi.fn().mockResolvedValue(pages.filter((p) => p.parent_id === null)),
    sharedPages: vi.fn().mockResolvedValue([]),
    subtree: vi.fn().mockImplementation(async (id: number) => ({ 1: pages.slice(0, 2), 3: [pages[2]] })[id] ?? []),
    trashedPages: vi.fn().mockResolvedValue([]),
    movePage: vi.fn().mockResolvedValue({}),
    myInvitations: vi.fn().mockResolvedValue([]),
  });
});
afterEach(cleanup);

describe("Hoàn tác chuyển trang", () => {
  it("chuyển trang xong hiện băng Hoàn tác, bấm thì đưa về trang cha cũ", async () => {
    render(<App />);
    await screen.findAllByText("Gốc B");
    const draggable = (title: string) =>
      screen.getAllByText(title).map((el) => el.closest("[draggable]")).find(Boolean) as HTMLElement;
    const child = draggable("Gốc B");
    const target = draggable("Gốc A");
    const data = new Map<string, string>();
    const dataTransfer = {
      setData: (k: string, v: string) => data.set(k, v),
      getData: (k: string) => data.get(k) ?? "",
      effectAllowed: "",
    };
    fireEvent.dragStart(child, { dataTransfer });
    fireEvent.drop(target, { dataTransfer });

    await waitFor(() => expect(mocked.movePage).toHaveBeenCalledWith(3, 1));
    expect(await screen.findByText(/Đã chuyển trang “Gốc B”/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Hoàn tác" }));
    await waitFor(() => expect(mocked.movePage).toHaveBeenLastCalledWith(3, null));
    expect(screen.queryByText(/Đã chuyển trang/)).toBeNull();
  });
});

void apiModule;
