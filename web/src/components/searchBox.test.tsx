import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { SearchHit } from "../api";
import { SearchBox } from "./SearchBox";

let hits: SearchHit[] = [];
vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = { search: () => Promise.resolve(hits) };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

afterEach(cleanup);

describe("Ô tìm kiếm", () => {
  it("hiện đoạn khớp nhất với chữ khớp được tô, bấm vào thì mở trang kèm đúng khối", async () => {
    hits = [
      {
        page_id: 7,
        title: "Quy trình nghỉ phép",
        excerpt: "Giới thiệu",
        score: 1,
        passage: { block_id: 42, text: "Nghỉ phép năm được duyệt bởi quản lý", marks: [[0, 9]], score: 3 },
      },
      { page_id: 8, title: "Chỉ khớp tên", excerpt: "Đoạn đầu trang", score: 0.5, passage: null },
    ];
    const onOpen = vi.fn();
    render(<SearchBox workspace={1} onOpen={onOpen} />);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "nghi phep" } });
    const mark = await screen.findByText("Nghỉ phép", { selector: "mark" });
    expect(mark).toBeTruthy();
    fireEvent.click(mark);
    expect(onOpen).toHaveBeenCalledWith(7, 42);
    // Chọn xong thì danh sách đóng lại, không che trang vừa mở.
    expect(screen.queryByText("Chỉ khớp tên")).toBeNull();
    // Kết quả chỉ khớp theo tên: không có khối để cuộn tới, chỉ mở trang.
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "chi khop ten" } });
    fireEvent.click(await screen.findByText("Chỉ khớp tên"));
    expect(onOpen).toHaveBeenLastCalledWith(8, undefined);
  });
});
