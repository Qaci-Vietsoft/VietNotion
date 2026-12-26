import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { ImportPanel } from "./ImportPanel";

/**
 * Nhập tệp từ Trang chủ / thanh bên: chưa mở trang nào, nên phải tạo (hoặc tìm) trang chứa ngay
 * trước khi gửi tệp, rồi xong thì mở đúng trang đó.
 */
const started: Array<{ page: number; format: string; name: string }> = [];

vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    startImport: (page: number, format: string, file: File) => {
      started.push({ page, format, name: file.name });
      return Promise.resolve({ id: 5, status: "running", total_items: 1, done_items: 0, preview: null, report: null, error: null });
    },
    importStatus: () =>
      Promise.resolve({ id: 5, status: "done", total_items: 1, done_items: 1, preview: null, report: null, error: null }),
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

afterEach(() => {
  cleanup();
  started.length = 0;
});

it("nhap_tu_ngoai_tao_trang_chua_truoc_roi_mo_trang_do_khi_xong", async () => {
  const prepare = vi.fn().mockResolvedValue(42);
  const onFinished = vi.fn();
  render(<ImportPanel prepare={prepare} hostTitle="Tệp đã nhập" onClose={() => {}} onFinished={onFinished} />);

  expect(screen.getByText(/Tệp sẽ nằm trong trang “Tệp đã nhập”/)).toBeTruthy();
  const input = document.querySelector('input[type="file"]') as HTMLInputElement;
  fireEvent.change(input, { target: { files: [new File(["# Bài 5"], "Sinh hoc bai 5.md")] } });
  fireEvent.click(screen.getByRole("button", { name: "Nhập", hidden: true }));

  await waitFor(() => expect(started).toEqual([{ page: 42, format: "markdown", name: "Sinh hoc bai 5.md" }]));
  expect(prepare).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(onFinished).toHaveBeenCalledWith("Đã nhập xong 1/1 mục từ tệp.", 42), { timeout: 2000 });
});

it("nhap_trong_trang_dung_dung_trang_do_khong_tao_trang_moi", async () => {
  const onFinished = vi.fn();
  render(<ImportPanel page={7} onClose={() => {}} onFinished={onFinished} />);
  const input = document.querySelector('input[type="file"]') as HTMLInputElement;
  fireEvent.change(input, { target: { files: [new File(["x"], "bai.docx")] } });
  fireEvent.click(screen.getByRole("button", { name: "Nhập", hidden: true }));
  await waitFor(() => expect(started).toEqual([{ page: 7, format: "word", name: "bai.docx" }]));
  await waitFor(() => expect(onFinished).toHaveBeenCalledWith("Đã nhập xong 1/1 mục từ tệp.", 7), { timeout: 2000 });
});
