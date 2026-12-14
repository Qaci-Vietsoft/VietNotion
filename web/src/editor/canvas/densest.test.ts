import { describe, expect, it } from "vitest";

import { densestCluster, shouldOfferReturn, viewportCenter, weight, type SceneElement } from "./densest";

const el = (id: string, x: number, y: number, extra: Partial<SceneElement> = {}): SceneElement => ({ id, type: "rectangle", x, y, width: 10, height: 10, ...extra });

describe("tâm của bảng vẽ", () => {
  it("bảng trống không có tâm; phần tử đã xoá không tính", () => {
    expect(densestCluster([])).toBeNull();
    expect(densestCluster([el("a", 0, 0, { isDeleted: true })])).toBeNull();
  });

  it("tâm là nơi nhiều chữ nhất, không bị vài nét lẻ ở xa kéo đi", () => {
    const crowd = [
      el("t1", 5000, 5000, { type: "text", text: "Một đoạn chữ khá dài ở giữa trang" }),
      el("t2", 5100, 5050, { type: "text", text: "Thêm một đoạn nữa ghi chú" }),
      el("s1", 5050, 5100, { type: "freedraw", points: new Array(300).fill(0) }),
    ];
    const strays = [el("x1", -9000, -9000), el("x2", 12000, -4000), el("x3", -3000, 20000)];
    const cluster = densestCluster([...strays, ...crowd])!;
    expect(cluster.members.map((m) => m.id).sort()).toEqual(["s1", "t1", "t2"]);
    expect(Math.abs(cluster.center.x - 5060)).toBeLessThan(100);
    expect(Math.abs(cluster.center.y - 5050)).toBeLessThan(100);
  });

  it("chữ nặng hơn hình, nét viết nặng theo số điểm", () => {
    expect(weight(el("a", 0, 0))).toBe(1);
    expect(weight(el("t", 0, 0, { type: "text", text: "x".repeat(50) }))).toBe(50);
    expect(weight(el("t", 0, 0, { type: "text", text: "x".repeat(5000) }))).toBe(200);
    expect(weight(el("f", 0, 0, { type: "freedraw", points: new Array(60).fill(0) }))).toBe(3);
  });

  it("kết quả ổn định khi hai cụm nặng bằng nhau", () => {
    const a = [el("a1", 0, 0), el("a2", 10, 10)];
    const b = [el("b1", 8000, 8000), el("b2", 8010, 8010)];
    const first = densestCluster([...a, ...b])!.members.map((m) => m.id);
    expect(densestCluster([...b, ...a])!.members.map((m) => m.id)).toEqual(first.length === 2 ? expect.arrayContaining(first) : first);
  });

  it("nút Về tâm chỉ hiện khi đã đi xa khỏi tâm", () => {
    const view = { scrollX: 0, scrollY: 0, width: 1000, height: 800, zoom: 1 };
    expect(viewportCenter(view)).toEqual({ x: 500, y: 400 });
    expect(shouldOfferReturn(view, { x: 500, y: 400 })).toBe(false);
    expect(shouldOfferReturn(view, { x: 600, y: 450 })).toBe(false);
    // Tâm đã trôi ra rìa (vẫn còn trong màn hình nhưng lệch hẳn khỏi giữa) hoặc ra ngoài.
    expect(shouldOfferReturn(view, { x: 900, y: 400 })).toBe(true);
    expect(shouldOfferReturn(view, { x: 500, y: 5000 })).toBe(true);
    // Thu nhỏ (zoom 0.5): cùng tâm nhưng khung nhìn rộng gấp đôi nên vẫn coi là gần.
    expect(shouldOfferReturn({ ...view, zoom: 0.5, scrollX: 0, scrollY: 0 }, { x: 900, y: 400 })).toBe(false);
  });
});
