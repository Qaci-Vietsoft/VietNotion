import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Backup } from "../api";
import { BackupPanel } from "./BackupPanel";

const item = (id: number, label = ""): Backup => ({ id, label, created_at: "2026-12-14T10:00:00Z", page_count: 12, size_bytes: 2048, created_by: "An" });
let list: Backup[] = [];
const created: string[] = [];
const restored: number[] = [];
const deleted: number[] = [];

vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    backups: () => Promise.resolve({ backups: list, limit: 20 }),
    createBackup: (_w: number, label: string) => {
      created.push(label);
      list = [item(list.length + 1, label), ...list];
      return Promise.resolve(list[0]);
    },
    restoreBackup: (_w: number, id: number) => {
      restored.push(id);
      return Promise.resolve({ root_page: 99, pages_restored: 12 });
    },
    deleteBackup: (_w: number, id: number) => {
      deleted.push(id);
      list = list.filter((b) => b.id !== id);
      return Promise.resolve({ deleted: id });
    },
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

beforeEach(() => {
  list = [item(1, "Trước khi dọn dẹp")];
  created.length = 0;
  restored.length = 0;
  deleted.length = 0;
  vi.stubGlobal("confirm", () => true);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Sao lưu", () => {
  it("liệt kê mốc thời gian, tạo bản mới kèm tên", async () => {
    render(<BackupPanel workspace={1} workspaceName="Nhóm" onRestored={vi.fn()} onClose={vi.fn()} />);
    await screen.findByText("Trước khi dọn dẹp");
    expect(screen.getByText(/12 trang/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Tên bản sao lưu"), { target: { value: "Cuối quý" } });
    fireEvent.click(screen.getByText("Tạo bản sao lưu"));
    await screen.findByText("Cuối quý");
    expect(created).toEqual(["Cuối quý"]);
  });

  it("phục hồi hỏi xác nhận rồi mở trang gốc mới; từ chối xác nhận thì không làm gì", async () => {
    const onRestored = vi.fn();
    render(<BackupPanel workspace={1} workspaceName="Nhóm" onRestored={onRestored} onClose={vi.fn()} />);
    await screen.findByText("Trước khi dọn dẹp");
    vi.stubGlobal("confirm", () => false);
    fireEvent.click(screen.getByText("Phục hồi"));
    expect(restored).toEqual([]);
    vi.stubGlobal("confirm", () => true);
    fireEvent.click(screen.getByText("Phục hồi"));
    await waitFor(() => expect(onRestored).toHaveBeenCalledWith(99));
    expect(restored).toEqual([1]);
  });

  it("xoá bản sao lưu sau khi xác nhận", async () => {
    render(<BackupPanel workspace={1} workspaceName="Nhóm" onRestored={vi.fn()} onClose={vi.fn()} />);
    fireEvent.click(await screen.findByLabelText("Xoá bản sao lưu 1"));
    await screen.findByText("Chưa có bản sao lưu nào.");
    expect(deleted).toEqual([1]);
  });
});
