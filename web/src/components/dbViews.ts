/**
 * Hàm thuần cho ba dạng xem của bảng dữ liệu: lịch, thư viện, dòng thời gian.
 *
 * Ngày là chuỗi `YYYY-MM-DD` (đúng cách máy chủ lưu cột Ngày). Mọi phép tính ngày chạy trên
 * "số ngày kể từ 1970-01-01 theo UTC" nên không dính múi giờ hay giờ mùa hè của trình duyệt.
 */

const DAY = 86_400_000;

/** Số ngày kể từ 1970-01-01, hoặc `null` nếu không phải một ngày hợp lệ. */
export function dayNumber(value: unknown): number | null {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return null;
  const time = Date.parse(`${value}T00:00:00Z`);
  if (Number.isNaN(time)) return null;
  // `Date.parse` nhận "2026-02-30" và đẩy sang tháng sau; chỉ nhận ngày không bị đẩy.
  return new Date(time).toISOString().slice(0, 10) === value ? Math.round(time / DAY) : null;
}

export function dayString(day: number): string {
  return new Date(day * DAY).toISOString().slice(0, 10);
}

export interface Dated {
  id: number;
  start: number | null;
  end: number | null;
}

/** Lưới tháng theo tuần bắt đầu từ thứ Hai (như lịch ở Việt Nam): mỗi tuần 7 ngày liên tiếp. */
export function monthGrid(year: number, month: number): string[][] {
  const first = dayNumber(`${year}-${String(month).padStart(2, "0")}-01`);
  if (first === null) return [];
  // Thứ của ngày đầu tháng: 1970-01-01 là thứ Năm. Đổi về 0 = thứ Hai … 6 = Chủ nhật.
  const offset = (((first + 3) % 7) + 7) % 7;
  const next = month === 12 ? dayNumber(`${year + 1}-01-01`)! : dayNumber(`${year}-${String(month + 1).padStart(2, "0")}-01`)!;
  const length = next - first;
  const weeks = Math.ceil((offset + length) / 7);
  return Array.from({ length: weeks }, (_, week) =>
    Array.from({ length: 7 }, (_, dayOfWeek) => dayString(first - offset + week * 7 + dayOfWeek)),
  );
}

/** Đổi tháng, giữ năm đúng khi vượt ranh giới. */
export function shiftMonth(year: number, month: number, by: number): { year: number; month: number } {
  const index = year * 12 + (month - 1) + by;
  return { year: Math.floor(index / 12), month: (index % 12) + 1 };
}

/** Hàng nào rơi vào ngày nào (chỉ ngày bắt đầu). */
export function byDay<T extends { cells: Record<string, unknown> }>(rows: T[], column: number): Map<string, T[]> {
  const map = new Map<string, T[]>();
  for (const row of rows) {
    const day = dayNumber(row.cells[String(column)]);
    if (day === null) continue;
    const key = dayString(day);
    map.set(key, [...(map.get(key) ?? []), row]);
  }
  return map;
}

export interface Bar<T> {
  row: T;
  /** Cột (0 = ngày đầu của khoảng), tính theo ngày. */
  offset: number;
  /** Số ngày bar kéo dài, ít nhất 1. */
  span: number;
}

export interface TimelineLayout<T> {
  from: number;
  to: number;
  bars: Bar<T>[];
  /** Hàng không có ngày bắt đầu hợp lệ: không đặt lên trục được. */
  undated: T[];
}

/**
 * Xếp hàng lên trục thời gian. Ngày kết thúc thiếu hoặc nhỏ hơn ngày bắt đầu thì bar dài một ngày,
 * để dữ liệu nhập sai không vẽ ra một bar âm.
 */
export function timelineLayout<T extends { cells: Record<string, unknown> }>(
  rows: T[],
  startColumn: number,
  endColumn: number | null,
): TimelineLayout<T> {
  const placed: Array<{ row: T; start: number; end: number }> = [];
  const undated: T[] = [];
  for (const row of rows) {
    const start = dayNumber(row.cells[String(startColumn)]);
    if (start === null) {
      undated.push(row);
      continue;
    }
    const rawEnd = endColumn === null ? null : dayNumber(row.cells[String(endColumn)]);
    placed.push({ row, start, end: rawEnd !== null && rawEnd >= start ? rawEnd : start });
  }
  if (!placed.length) return { from: 0, to: 0, bars: [], undated };
  const from = Math.min(...placed.map((item) => item.start));
  const to = Math.max(...placed.map((item) => item.end));
  const bars = placed
    .sort((a, b) => a.start - b.start || a.end - b.end)
    .map((item) => ({ row: item.row, offset: item.start - from, span: item.end - item.start + 1 }));
  return { from, to, bars, undated };
}
