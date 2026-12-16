import type { Stroke } from "../HandwritingBlock";
import { HIGHLIGHTER_OPACITY } from "../HandwritingBlock";

/**
 * Đổi các nét của khung viết tay cũ thành phần tử `freedraw` của bảng vẽ, để trang cũ chuyển được
 * sang khối bảng vẽ mà không mất chữ viết tay. Toạ độ điểm trong `freedraw` tính **tương đối** so với
 * `(x, y)` của phần tử (điểm đầu), nên ở đây đặt `(x, y)` là điểm đầu và lùi các điểm còn lại.
 */
export function strokesToScene(strokes: Stroke[]): Array<Record<string, unknown>> {
  const scene: Array<Record<string, unknown>> = [];
  strokes.forEach((stroke, index) => {
    const points = Array.isArray(stroke.points) ? stroke.points.filter((p) => Array.isArray(p) && p.length >= 2) : [];
    if (points.length === 0) return;
    const [x0, y0] = points[0];
    const rel = points.map(([x, y]) => [x - x0, y - y0] as [number, number]);
    const xs = rel.map((p) => p[0]);
    const ys = rel.map((p) => p[1]);
    scene.push({
      id: `ink-${index}-${Math.abs(Math.round(x0 * 7 + y0 * 13))}`,
      type: "freedraw",
      x: x0,
      y: y0,
      width: Math.max(...xs) - Math.min(...xs),
      height: Math.max(...ys) - Math.min(...ys),
      angle: 0,
      strokeColor: stroke.color,
      backgroundColor: "transparent",
      fillStyle: "solid",
      // Excalidraw dùng độ dày theo bậc 1/2/4; nét dạ dày hơn thì lấy bậc 4.
      strokeWidth: stroke.tool === "highlighter" ? 4 : stroke.width > 3 ? 2 : 1,
      strokeStyle: "solid",
      roughness: 0,
      opacity: stroke.tool === "highlighter" ? Math.round(HIGHLIGHTER_OPACITY * 100) : 100,
      groupIds: [],
      frameId: null,
      roundness: null,
      seed: index + 1,
      version: 1,
      versionNonce: index + 1,
      isDeleted: false,
      boundElements: null,
      updated: 1,
      link: null,
      locked: false,
      points: rel,
      pressures: [],
      simulatePressure: true,
      lastCommittedPoint: rel[rel.length - 1],
    });
  });
  return scene;
}
