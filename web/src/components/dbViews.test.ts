import { describe, expect, it } from "vitest";

import { byDay, dayNumber, dayString, monthGrid, shiftMonth, timelineLayout } from "./dbViews";

const row = (id: number, cells: Record<string, unknown>) => ({ id, cells });

describe("dbViews", () => {
  it("chỉ nhận ngày có thật", () => {
    expect(dayNumber("2026-12-14")).not.toBeNull();
    expect(dayNumber("2026-02-30")).toBeNull();
    expect(dayNumber("14/12/2026")).toBeNull();
    expect(dayNumber(20261214)).toBeNull();
    expect(dayString(dayNumber("2024-02-29")!)).toBe("2024-02-29");
  });

  it("lưới tháng bắt đầu từ thứ Hai và đủ tuần", () => {
    // Tháng 12/2026: ngày 1 là thứ Ba, ngày 31 là thứ Năm → 5 tuần.
    const grid = monthGrid(2026, 12);
    expect(grid).toHaveLength(5);
    expect(grid[0][0]).toBe("2026-11-30"); // Thứ Hai trước ngày 1
    expect(grid[0][1]).toBe("2026-12-01"); // Thứ Ba
    expect(grid[4][6]).toBe("2027-01-03");
    expect(grid.every((week) => week.length === 7)).toBe(true);
    // Tháng 2/2027 bắt đầu thứ Hai và đủ 28 ngày → đúng 4 tuần.
    expect(monthGrid(2027, 2)).toHaveLength(4);
  });

  it("đổi tháng qua ranh giới năm", () => {
    expect(shiftMonth(2026, 12, 1)).toEqual({ year: 2027, month: 1 });
    expect(shiftMonth(2026, 1, -1)).toEqual({ year: 2025, month: 12 });
    expect(shiftMonth(2026, 6, 0)).toEqual({ year: 2026, month: 6 });
  });

  it("gom hàng theo ngày, bỏ hàng không có ngày", () => {
    const map = byDay([row(1, { "5": "2026-12-14" }), row(2, { "5": "2026-12-14" }), row(3, {}), row(4, { "5": "x" })], 5);
    expect([...map.keys()]).toEqual(["2026-12-14"]);
    expect(map.get("2026-12-14")?.map((r) => r.id)).toEqual([1, 2]);
  });

  it("dòng thời gian: bar theo ngày, thiếu hoặc sai ngày kết thúc thì dài một ngày", () => {
    const layout = timelineLayout(
      [
        row(1, { "1": "2026-12-10", "2": "2026-12-14" }),
        row(2, { "1": "2026-12-12" }),
        row(3, { "1": "2026-12-13", "2": "2026-12-01" }),
        row(4, {}),
      ],
      1,
      2,
    );
    expect(layout.undated.map((r) => r.id)).toEqual([4]);
    expect(layout.bars.map((b) => [b.row.id, b.offset, b.span])).toEqual([
      [1, 0, 5],
      [2, 2, 1],
      [3, 3, 1],
    ]);
    expect(layout.to - layout.from).toBe(4);
    expect(timelineLayout([], 1, null).bars).toEqual([]);
  });
});
