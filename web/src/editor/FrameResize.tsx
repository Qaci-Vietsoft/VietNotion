import { useRef, useState } from "react";

/**
 * Tay nắm đổi chiều cao của một khung (viết tay, nhúng). Kéo chuột / bút / ngón tay lên xuống; có
 * bàn phím (mũi tên lên/xuống, Home để về mặc định); bấm đúp cũng về mặc định.
 *
 * Trong lúc kéo chỉ đổi chiều cao hiển thị (`onLive`); chỉ khi thả tay mới `onCommit` ghi vào khối,
 * để một lần kéo là một lần lưu chứ không phải hàng trăm lần.
 */
export const clampHeight = (value: number, min: number, max: number) => Math.min(max, Math.max(min, Math.round(value)));

export function FrameResizeGrip({
  height,
  min = 120,
  max = 2400,
  fallback,
  onLive,
  onCommit,
}: {
  height: number;
  min?: number;
  max?: number;
  /** Chiều cao mặc định, để bấm đúp / Home về lại. */
  fallback: number;
  onLive: (height: number) => void;
  onCommit: (height: number) => void;
}) {
  const drag = useRef<{ startY: number; startHeight: number; last: number } | null>(null);
  const [active, setActive] = useState(false);
  const step = 24;

  return (
    <div
      className="vn-frame-grip"
      data-active={active}
      role="separator"
      aria-orientation="horizontal"
      aria-label="Kéo để đổi chiều cao khung"
      aria-valuenow={height}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      contentEditable={false}
      title="Kéo để đổi chiều cao (bấm đúp để về mặc định)"
      onPointerDown={(event) => {
        event.preventDefault();
        event.stopPropagation();
        (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
        drag.current = { startY: event.clientY, startHeight: height, last: height };
        setActive(true);
      }}
      onPointerMove={(event) => {
        const current = drag.current;
        if (!current) return;
        const next = clampHeight(current.startHeight + (event.clientY - current.startY), min, max);
        current.last = next;
        onLive(next);
      }}
      onPointerUp={(event) => {
        const current = drag.current;
        drag.current = null;
        setActive(false);
        (event.currentTarget as HTMLElement).releasePointerCapture?.(event.pointerId);
        if (current && current.last !== current.startHeight) onCommit(current.last);
      }}
      onPointerCancel={() => {
        const current = drag.current;
        drag.current = null;
        setActive(false);
        if (current) onLive(current.startHeight);
      }}
      onDoubleClick={() => onCommit(fallback)}
      onKeyDown={(event) => {
        event.stopPropagation();
        const move = event.key === "ArrowDown" ? step : event.key === "ArrowUp" ? -step : 0;
        if (move) {
          event.preventDefault();
          onCommit(clampHeight(height + move, min, max));
        } else if (event.key === "Home") {
          event.preventDefault();
          onCommit(fallback);
        }
      }}
    />
  );
}
