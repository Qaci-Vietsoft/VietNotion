import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { DbColumn } from "../api";
import { cellText, ComputedCell, formatNumber, RelationCell } from "./DbComputed";

afterEach(cleanup);

const relation: DbColumn = { id: 5, name: "Khách", kind: "relation", required: false, config: { target_table: 2 } };

describe("cột quan hệ / tổng hợp / công thức", () => {
  it("chữ hiển thị: quan hệ là tên hàng, số gọn, lỗi là #LỖI", () => {
    expect(cellText([{ id: 1, title: "Công ty A" }, { id: 2, title: "" }])).toBe("Công ty A, Không tên");
    expect(cellText(3000)).toBe("3000");
    expect(cellText(0.1 + 0.2)).toBe("0.3");
    expect(cellText({ error: "chia cho 0" })).toBe("#LỖI");
    expect(cellText(null)).toBe("");
    expect(formatNumber(1 / 3)).toBe("0.333333");
  });

  it("công thức lỗi hiện #LỖI kèm lý do khi rê chuột, không làm vỡ ô", () => {
    render(<ComputedCell value={{ error: "chia cho 0" }} />);
    expect(screen.getByText("#LỖI").getAttribute("title")).toBe("chia cho 0");
  });

  it("ô quan hệ hiện các hàng liên kết, bấm mở trang, bấm ✕ bỏ liên kết", () => {
    const onOpen = vi.fn();
    const onChange = vi.fn();
    render(
      <RelationCell
        column={relation}
        value={[{ id: 11, title: "Công ty A" }, { id: 12, title: "Công ty B" }]}
        canEdit
        onOpen={onOpen}
        onChange={onChange}
      />,
    );
    fireEvent.click(screen.getByText("Công ty A"));
    expect(onOpen).toHaveBeenCalledWith(11);
    fireEvent.click(screen.getByLabelText("Bỏ liên kết Công ty A"));
    expect(onChange).toHaveBeenCalledWith([12]);
  });

  it("người chỉ xem thấy liên kết nhưng không có nút thêm hay bỏ", () => {
    render(<RelationCell column={relation} value={[{ id: 11, title: "Công ty A" }]} canEdit={false} onOpen={vi.fn()} onChange={vi.fn()} />);
    expect(screen.getByText("Công ty A")).toBeTruthy();
    expect(screen.queryByLabelText(/Bỏ liên kết/)).toBeNull();
    expect(screen.queryByLabelText(/Liên kết hàng/)).toBeNull();
  });
});
