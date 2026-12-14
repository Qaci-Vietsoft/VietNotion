import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { clampHeight, FrameResizeGrip } from "./FrameResize";

afterEach(cleanup);

const pointer = (type: string, clientY: number) => new MouseEvent(type, { bubbles: true, cancelable: true, clientY });

function mount(height = 220) {
  const onLive = vi.fn();
  const onCommit = vi.fn();
  render(<FrameResizeGrip height={height} fallback={220} onLive={onLive} onCommit={onCommit} />);
  return { grip: screen.getByRole("separator"), onLive, onCommit };
}

describe("tay nắm đổi chiều cao khung", () => {
  it("kéo xuống: hiển thị đi theo tay, chỉ ghi MỘT lần khi thả", () => {
    const { grip, onLive, onCommit } = mount();
    fireEvent(grip, pointer("pointerdown", 100));
    fireEvent(grip, pointer("pointermove", 140));
    fireEvent(grip, pointer("pointermove", 180));
    expect(onLive).toHaveBeenLastCalledWith(300);
    expect(onCommit).not.toHaveBeenCalled();
    fireEvent(grip, pointer("pointerup", 180));
    expect(onCommit).toHaveBeenCalledTimes(1);
    expect(onCommit).toHaveBeenCalledWith(300);
  });

  it("không vượt giới hạn nhỏ nhất và lớn nhất", () => {
    expect(clampHeight(10, 120, 2400)).toBe(120);
    expect(clampHeight(99999, 120, 2400)).toBe(2400);
    const { grip, onCommit } = mount(200);
    fireEvent(grip, pointer("pointerdown", 500));
    fireEvent(grip, pointer("pointermove", 0));
    fireEvent(grip, pointer("pointerup", 0));
    expect(onCommit).toHaveBeenCalledWith(120);
  });

  it("chạm mà không kéo thì không ghi gì", () => {
    const { grip, onCommit } = mount();
    fireEvent(grip, pointer("pointerdown", 100));
    fireEvent(grip, pointer("pointerup", 100));
    expect(onCommit).not.toHaveBeenCalled();
  });

  it("bàn phím: mũi tên đổi 24 điểm, Home và bấm đúp về mặc định", () => {
    const { grip, onCommit } = mount(300);
    fireEvent.keyDown(grip, { key: "ArrowDown" });
    expect(onCommit).toHaveBeenLastCalledWith(324);
    fireEvent.keyDown(grip, { key: "ArrowUp" });
    expect(onCommit).toHaveBeenLastCalledWith(276);
    fireEvent.keyDown(grip, { key: "Home" });
    expect(onCommit).toHaveBeenLastCalledWith(220);
    fireEvent.doubleClick(grip);
    expect(onCommit).toHaveBeenLastCalledWith(220);
  });
});
