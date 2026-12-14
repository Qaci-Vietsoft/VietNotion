/**
 * Tâm của bảng vẽ vô tận: nơi có **nhiều nội dung nhất** (chữ và nét viết tay), không phải tâm hình
 * học của mọi thứ — vài nét nguệch ngoạc ở xa không kéo tâm đi chỗ khác.
 *
 * Chia mặt phẳng thành các ô vuông, cộng "trọng lượng" của phần tử trong ô và 8 ô lân cận, lấy cụm
 * nặng nhất. Chữ nặng theo số ký tự, nét viết tay theo số điểm, hình thường nặng 1.
 */

export interface SceneElement {
  id: string;
  type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isDeleted?: boolean;
  text?: string;
  points?: unknown[];
}

export interface Cluster {
  /** Tâm theo trọng lượng của cụm. */
  center: { x: number; y: number };
  members: SceneElement[];
}

export const CELL = 800;

export function weight(element: SceneElement): number {
  if (element.type === "text") return Math.min(200, Math.max(1, (element.text ?? "").length));
  if (element.type === "freedraw") return 1 + Math.min(20, (element.points?.length ?? 0) / 30);
  return 1;
}

const centerOf = (e: SceneElement) => ({ x: e.x + e.width / 2, y: e.y + e.height / 2 });

export function densestCluster(elements: readonly SceneElement[], cell = CELL): Cluster | null {
  const live = elements.filter((e) => !e.isDeleted && Number.isFinite(e.x) && Number.isFinite(e.y));
  if (!live.length) return null;
  const cellOf = (e: SceneElement) => {
    const c = centerOf(e);
    return [Math.floor(c.x / cell), Math.floor(c.y / cell)] as const;
  };
  const own = new Map<string, number>();
  for (const e of live) {
    const [cx, cy] = cellOf(e);
    const key = `${cx},${cy}`;
    own.set(key, (own.get(key) ?? 0) + weight(e));
  }
  let best: { key: string; cx: number; cy: number; total: number; own: number } | null = null;
  for (const key of own.keys()) {
    const [cx, cy] = key.split(",").map(Number);
    let total = 0;
    for (let dx = -1; dx <= 1; dx += 1) for (let dy = -1; dy <= 1; dy += 1) total += own.get(`${cx + dx},${cy + dy}`) ?? 0;
    const mine = own.get(key) ?? 0;
    // Hoà thì lấy ô tự nó nặng hơn, rồi ô có toạ độ nhỏ hơn: kết quả ổn định, không nhảy giữa các lần gọi.
    if (!best || total > best.total || (total === best.total && (mine > best.own || (mine === best.own && key < best.key)))) {
      best = { key, cx, cy, total, own: mine };
    }
  }
  const members = live.filter((e) => {
    const [cx, cy] = cellOf(e);
    return Math.abs(cx - best!.cx) <= 1 && Math.abs(cy - best!.cy) <= 1;
  });
  let sum = 0;
  let x = 0;
  let y = 0;
  for (const e of members) {
    const w = weight(e);
    const c = centerOf(e);
    sum += w;
    x += c.x * w;
    y += c.y * w;
  }
  return { center: { x: x / sum, y: y / sum }, members };
}

export interface ViewState {
  scrollX: number;
  scrollY: number;
  width: number;
  height: number;
  zoom: number;
}

/** Điểm (theo toạ độ bảng vẽ) đang nằm giữa màn hình. */
export function viewportCenter(view: ViewState) {
  return { x: -view.scrollX + view.width / (2 * view.zoom), y: -view.scrollY + view.height / (2 * view.zoom) };
}

/**
 * Có nên hiện nút "Về tâm"? Khi tâm đã rời khỏi vùng giữa màn hình (ngoài 35% mỗi bên của khung nhìn),
 * kể cả khi nó vẫn còn trong khung nhìn — người dùng đã đi xa khỏi chỗ chính.
 */
export function shouldOfferReturn(view: ViewState, center: { x: number; y: number }): boolean {
  const here = viewportCenter(view);
  const halfW = view.width / view.zoom;
  const halfH = view.height / view.zoom;
  return Math.abs(center.x - here.x) > halfW * 0.35 || Math.abs(center.y - here.y) > halfH * 0.35;
}
