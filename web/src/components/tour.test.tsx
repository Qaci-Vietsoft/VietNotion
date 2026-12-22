import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { markTourSeen, placeCard, Tour, tourSeen, type TourStep } from "./Tour";

/** Tour hướng dẫn trong app: bỏ bước không có trên màn hình, chuyển bước bằng nút và phím, nhớ đã xem. */

function rect(top: number, left: number, width: number, height: number): DOMRect {
  const box = { top, left, width, height, right: left + width, bottom: top + height, x: left, y: top };
  return { ...box, toJSON: () => box } as DOMRect;
}

const steps: TourStep[] = [
  { title: "Chào mừng", body: <p>Mở đầu</p> },
  { target: "#co-that", title: "Tìm kiếm", body: <p>Gõ không dấu</p> },
  { target: "#khong-co", title: "Nút ẩn", body: <p>Không hiện</p> },
];

async function open(onClose = vi.fn()) {
  render(
    <>
      <div id="co-that">ô tìm</div>
      <Tour steps={steps} onClose={onClose} />
    </>,
  );
  const target = document.getElementById("co-that")!;
  target.getBoundingClientRect = () => rect(100, 40, 200, 32);
  // Tour chọn bước ở khung hình kế tiếp.
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 40));
  });
  return onClose;
}

beforeEach(() => localStorage.clear());
afterEach(() => localStorage.clear());

describe("tour hướng dẫn", () => {
  it("bo_buoc_co_phan_tu_khong_hien_va_dem_dung_so_buoc", async () => {
    await open();
    expect(screen.getByText("1 / 2")).toBeTruthy();
    expect(screen.getByRole("dialog", { name: "Chào mừng" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Tiếp" }));
    expect(screen.getByText("2 / 2")).toBeTruthy();
    expect(screen.getByRole("dialog", { name: "Tìm kiếm" })).toBeTruthy();
    expect(document.querySelector(".vn-tour-spot")).toBeTruthy();
    expect(screen.queryByText("Nút ẩn")).toBeNull();
  });

  it("phim_mui_ten_chuyen_buoc_va_esc_dong", async () => {
    const onClose = await open();
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByText("2 / 2")).toBeTruthy();
    fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(screen.getByText("1 / 2")).toBeTruthy();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("buoc_cuoi_co_nut_xong_va_quay_lai", async () => {
    const onClose = await open();
    expect(screen.queryByRole("button", { name: "Quay lại" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Tiếp" }));
    fireEvent.click(screen.getByRole("button", { name: "Quay lại" }));
    expect(screen.getByText("1 / 2")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Tiếp" }));
    fireEvent.click(screen.getByRole("button", { name: "Xong" }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("nho_tour_da_xem", () => {
    expect(tourSeen("app")).toBe(false);
    markTourSeen("app");
    expect(tourSeen("app")).toBe(true);
    expect(tourSeen("page")).toBe(false);
  });

  it("dat_the_duoi_vung_khoanh_khong_du_cho_thi_len_tren", () => {
    const view = { width: 1200, height: 800 };
    const card = { width: 360, height: 200 };
    expect(placeCard({ top: 100, left: 40, width: 200, height: 40 }, card, view)).toEqual({ top: 152, left: 40 });
    expect(placeCard({ top: 700, left: 40, width: 200, height: 40 }, card, view)).toEqual({ top: 488, left: 40 });
    expect(placeCard(null, card, view)).toEqual({ top: 300, left: 420 });
  });
});
