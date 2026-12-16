import { createReactBlockSpec } from "@blocknote/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { strokesToScene } from "./canvas/fromStrokes";
import { FrameResizeGrip } from "./FrameResize";

/**
 * Khung riêng cho chữ viết tay.
 *
 * Lưu theo **nét**, không lưu ảnh: mỗi nét là một dãy điểm kèm công cụ, màu và độ dày. Nhờ
 * vậy tẩy được đúng một nét, và mở trang ở máy khác thì mọi nét hiện lại đúng chỗ.
 *
 * Hai điều dễ làm sai, nên nói rõ ở đây:
 *
 * * **Cuộn trang.** Vuốt ngón tay trên khung mà chưa bật công cụ vẽ thì khung không nhận nét
 *   nào và cũng không chặn sự kiện, nên trang cuộn như thường. Bút cảm ứng thì luôn vẽ được
 *   mà không phải bật gì.
 * * **Bút dạ quang nằm dưới.** Nét dạ quang được vẽ trước và trong suốt một phần, nên chữ đã
 *   có vẫn đọc được qua lớp tô.
 */

export type StrokeTool = "pen" | "highlighter";
/** `"off"` là chưa bật công cụ nào: lúc đó ngón tay dùng để cuộn trang, không để vẽ. */
export type ActiveTool = StrokeTool | "eraser" | "off";

export interface Stroke {
  tool: StrokeTool;
  color: string;
  width: number;
  /** Dãy điểm `[x, y]`, tọa độ trong khung. */
  points: [number, number][];
}

/** Độ mờ của nét dạ quang: đủ thấy màu, vẫn đọc được chữ bên dưới. */
export const HIGHLIGHTER_OPACITY = 0.35;

const PEN_WIDTH = 2.5;
const HIGHLIGHTER_WIDTH = 18;

const COLORS = [
  { value: "#1f2937", label: "Mực đen" },
  { value: "#b4332a", label: "Mực đỏ" },
  { value: "#1d4ed8", label: "Mực xanh" },
  { value: "#fde047", label: "Vàng dạ quang" },
];

/** Khoảng cách tối đa từ chỗ chạm tới một nét thì coi là chạm trúng nét đó. */
const ERASER_REACH = 12;

export function parseStrokes(raw: unknown): Stroke[] {
  if (typeof raw !== "string" || raw.trim() === "") return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as Stroke[]) : [];
  } catch {
    // Dữ liệu hỏng thì coi như khung trống còn hơn làm vỡ cả trang.
    return [];
  }
}

/** Khoảng cách từ một điểm tới đoạn thẳng `a`–`b`. */
function distanceToSegment(
  point: [number, number],
  a: [number, number],
  b: [number, number],
): number {
  const [px, py] = point;
  const [ax, ay] = a;
  const [bx, by] = b;
  const dx = bx - ax;
  const dy = by - ay;
  const lengthSquared = dx * dx + dy * dy;
  const t =
    lengthSquared === 0 ? 0 : Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / lengthSquared));
  const cx = ax + t * dx;
  const cy = ay + t * dy;
  return Math.hypot(px - cx, py - cy);
}

/** Nét nào nằm dưới chỗ chạm; nét vẽ sau nằm trên nên được xét trước. */
export function strokeAt(strokes: Stroke[], point: [number, number]): number {
  for (let index = strokes.length - 1; index >= 0; index -= 1) {
    const stroke = strokes[index];
    const reach = ERASER_REACH + stroke.width / 2;
    const { points } = stroke;
    if (points.length === 1) {
      if (Math.hypot(point[0] - points[0][0], point[1] - points[0][1]) <= reach) return index;
      continue;
    }
    for (let step = 1; step < points.length; step += 1) {
      if (distanceToSegment(point, points[step - 1], points[step]) <= reach) return index;
    }
  }
  return -1;
}

function pathOf(stroke: Stroke): string {
  return stroke.points
    .map(([x, y], index) => `${index === 0 ? "M" : "L"}${x.toFixed(2)} ${y.toFixed(2)}`)
    .join(" ");
}

export const HandwritingBlock = createReactBlockSpec(
  {
    type: "handwriting",
    content: "none",
    propSchema: {
      // Thuộc tính của BlockNote chỉ nhận giá trị đơn, nên danh sách nét đi dưới dạng JSON.
      // Lúc lưu lên máy chủ nó được đọc lại thành mảng (`serialize.ts`).
      strokes: { default: "[]" },
      height: { default: 220 },
      /** Chú thích do người viết đặt; là phần chữ duy nhất mà tìm kiếm và AI đọc được. */
      caption: { default: "" },
    },
  },
  {
    render: ({ block, editor }) => {
      const strokes = useMemo(() => parseStrokes(block.props.strokes), [block.props.strokes]);
      const [tool, setTool] = useState<ActiveTool>("off");
      const [color, setColor] = useState(COLORS[0].value);
      const [drawing, setDrawing] = useState<Stroke | null>(null);
      const surface = useRef<SVGSVGElement>(null);
      const [caption, setCaption] = useState<string>(block.props.caption);
      const saveCaption = () => {
        if (caption !== block.props.caption) editor.updateBlock(block, { props: { caption } });
      };
      const savedHeight = Number(block.props.height) || 220;
      // Trong lúc kéo tay nắm: chiều cao hiển thị đi trước, chưa ghi vào khối.
      const [liveHeight, setLiveHeight] = useState<number | null>(null);
      useEffect(() => setLiveHeight(null), [savedHeight]);
      const height = liveHeight ?? savedHeight;

      const commit = useCallback(
        (next: Stroke[]) => {
          editor.updateBlock(block, { props: { strokes: JSON.stringify(next) } });
        },
        [block, editor],
      );

      const pointIn = (event: React.PointerEvent): [number, number] => {
        const box = surface.current?.getBoundingClientRect();
        return [event.clientX - (box?.left ?? 0), event.clientY - (box?.top ?? 0)];
      };

      /**
       * Khung chỉ nhận nét từ bút cảm ứng, hoặc khi người dùng đã bật một công cụ vẽ.
       * Ngón tay trên một khung chưa bật công cụ là thao tác cuộn trang, không phải nét vẽ.
       */
      const acceptsInk = (event: React.PointerEvent): boolean =>
        event.pointerType === "pen" || tool !== "off";

      const onPointerDown = (event: React.PointerEvent) => {
        if (!editor.isEditable || !acceptsInk(event)) return;
        const point = pointIn(event);
        if (tool === "eraser") {
          // Chặn ở đây thôi: tẩy xong thì không cần kéo tiếp.
          event.preventDefault();
          const hit = strokeAt(strokes, point);
          if (hit >= 0) commit(strokes.filter((_, index) => index !== hit));
          return;
        }
        event.preventDefault();
        const pen: StrokeTool = tool === "highlighter" ? "highlighter" : "pen";
        setDrawing({
          tool: pen,
          color,
          width: pen === "highlighter" ? HIGHLIGHTER_WIDTH : PEN_WIDTH,
          points: [point],
        });
        surface.current?.setPointerCapture?.(event.pointerId);
      };

      const onPointerMove = (event: React.PointerEvent) => {
        if (!drawing) return;
        event.preventDefault();
        setDrawing({ ...drawing, points: [...drawing.points, pointIn(event)] });
      };

      const onPointerUp = (event: React.PointerEvent) => {
        if (!drawing) return;
        event.preventDefault();
        commit([...strokes, drawing]);
        setDrawing(null);
        surface.current?.releasePointerCapture?.(event.pointerId);
      };

      const shown = drawing ? [...strokes, drawing] : strokes;
      // Nét dạ quang vẽ trước nên nằm **dưới**; chữ và nét bút ở trên vẫn đọc được.
      const behind = shown.filter((stroke) => stroke.tool === "highlighter");
      const above = shown.filter((stroke) => stroke.tool !== "highlighter");

      const toolButton = (value: ActiveTool, label: string, glyph: string) => (
        <button
          key={value}
          type="button"
          className="vn-ink-tool"
          aria-pressed={tool === value}
          title={label}
          aria-label={label}
          contentEditable={false}
          onClick={() => setTool(tool === value ? "off" : value)}
        >
          {glyph}
        </button>
      );

      return (
        <div className="vn-ink" data-type="handwriting" data-tool={tool}>
          <div className="vn-ink-bar" contentEditable={false}>
            {toolButton("pen", "Bút", "✒")}
            {toolButton("highlighter", "Bút dạ quang", "▭")}
            {toolButton("eraser", "Tẩy", "⌫")}
            <span className="vn-ink-colors">
              {COLORS.map((swatch) => (
                <button
                  key={swatch.value}
                  type="button"
                  className="vn-ink-color"
                  style={{ background: swatch.value }}
                  aria-pressed={color === swatch.value}
                  title={swatch.label}
                  aria-label={swatch.label}
                  onClick={() => setColor(swatch.value)}
                />
              ))}
            </span>
            <span className="vn-ink-hint">
              {tool === "off"
                ? "Bút cảm ứng viết được ngay; ngón tay dùng để cuộn trang."
                : "Đang bật công cụ vẽ — vuốt ngón tay sẽ thành nét."}
            </span>
          </div>
          <svg
            ref={surface}
            className="vn-ink-surface"
            data-testid="vn-ink-surface"
            height={height}
            // Chưa bật công cụ thì nhường thao tác cuộn dọc cho trình duyệt.
            style={{ touchAction: tool === "off" ? "pan-y" : "none" }}
            onPointerDown={onPointerDown}
            onPointerMove={onPointerMove}
            onPointerUp={onPointerUp}
            onPointerCancel={onPointerUp}
            role="img"
            aria-label={`Khung viết tay, ${strokes.length} nét`}
          >
            <g className="vn-ink-behind" opacity={HIGHLIGHTER_OPACITY}>
              {behind.map((stroke, index) => (
                <path
                  key={`behind-${index}`}
                  d={pathOf(stroke)}
                  stroke={stroke.color}
                  strokeWidth={stroke.width}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  fill="none"
                  data-tool={stroke.tool}
                />
              ))}
            </g>
            <g className="vn-ink-above">
              {above.map((stroke, index) => (
                <path
                  key={`above-${index}`}
                  d={pathOf(stroke)}
                  stroke={stroke.color}
                  strokeWidth={stroke.width}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  fill="none"
                  data-tool={stroke.tool}
                />
              ))}
            </g>
          </svg>
          {editor.isEditable ? (
            <FrameResizeGrip
              height={height}
              fallback={220}
              onLive={setLiveHeight}
              onCommit={(next) => editor.updateBlock(block, { props: { height: next } })}
            />
          ) : null}
          {editor.isEditable ? (
            <button
              type="button"
              className="vn-ink-convert"
              contentEditable={false}
              onClick={() =>
                editor.replaceBlocks(
                  [block],
                  [
                    {
                      type: "canvas",
                      props: {
                        scene: JSON.stringify(strokesToScene(strokes)),
                        caption: String(block.props.caption ?? ""),
                        height: Math.max(240, Number(block.props.height) || 240),
                      },
                    } as never,
                  ],
                )
              }
            >
              ⤢ Chuyển sang bảng vẽ (thêm hình, chữ, ảnh)
            </button>
          ) : null}
          {editor.isEditable ? (
            <input
              className="vn-ink-caption"
              aria-label="Chú thích khung viết tay"
              placeholder="Chú thích (ví dụ: Sơ đồ luồng duyệt nghỉ phép) — để tìm kiếm và AI đọc được"
              value={caption}
              contentEditable={false}
              onChange={(event) => setCaption(event.target.value)}
              onBlur={saveCaption}
              onKeyDown={(event) => {
                // Không để trình soạn thảo bắt phím (Enter tách khối, Backspace xoá khối…).
                event.stopPropagation();
                if (event.key === "Enter") {
                  event.preventDefault();
                  saveCaption();
                }
              }}
            />
          ) : block.props.caption ? (
            <p className="vn-ink-caption">{block.props.caption}</p>
          ) : null}
        </div>
      );
    },
  },
);
