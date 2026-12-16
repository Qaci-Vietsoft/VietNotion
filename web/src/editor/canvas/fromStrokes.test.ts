import { describe, expect, it } from "vitest";

import type { Stroke } from "../HandwritingBlock";
import { strokesToScene } from "./fromStrokes";

const pen: Stroke = { tool: "pen", color: "#1f2937", width: 2.5, points: [[10, 20], [30, 25], [50, 60]] };

describe("strokesToScene", () => {
  it("đặt điểm đầu làm gốc và lùi các điểm còn lại", () => {
    const [el] = strokesToScene([pen]);
    expect(el).toMatchObject({ type: "freedraw", x: 10, y: 20, width: 40, height: 40, strokeColor: "#1f2937" });
    expect(el.points).toEqual([[0, 0], [20, 5], [40, 40]]);
  });

  it("bút dạ mờ hơn bút thường và giữ thứ tự nét", () => {
    const scene = strokesToScene([pen, { ...pen, tool: "highlighter", color: "#fde047", width: 18 }]);
    expect(scene.map((e) => e.opacity)).toEqual([100, 35]);
    expect(new Set(scene.map((e) => e.id)).size).toBe(2);
  });

  it("bỏ nét rỗng hoặc hỏng", () => {
    expect(strokesToScene([{ ...pen, points: [] }, { ...pen, points: [[1] as never] }])).toEqual([]);
  });
});
