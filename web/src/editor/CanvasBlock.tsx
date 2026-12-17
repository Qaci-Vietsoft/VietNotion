import { createReactBlockSpec } from "@blocknote/react";
import { lazy, Suspense, useEffect, useMemo, useState } from "react";

import { parseFiles } from "./canvas/images";
import { FrameResizeGrip } from "./FrameResize";

/**
 * Khối "bảng vẽ tự do": trong trang chỉ là một thẻ gọn (bản xem trước + chú thích); bấm để mở **trang
 * riêng toàn màn hình** với không gian vẽ vô tận. Phần tử vẽ lưu trong `props.scene`.
 *
 * Thư viện vẽ rất nặng nên chỉ nạp khi bấm mở (`lazy`): mở một trang có bảng vẽ không tải thêm gì.
 */

const CanvasStudio = lazy(() => import("./canvas/CanvasStudio"));

type Scene = Array<Record<string, unknown>>;

export function parseScene(raw: unknown): Scene {
  if (typeof raw !== "string" || raw.trim() === "") return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as Scene) : [];
  } catch {
    return [];
  }
}

export const CanvasBlock = createReactBlockSpec(
  {
    type: "canvas",
    content: "none",
    propSchema: {
      scene: { default: "[]" },
      /** Bản đồ `fileId → /api/attachments/<id>` của ảnh trong bảng vẽ (chuỗi JSON như `scene`). */
      files: { default: "{}" },
      preview: { default: "" },
      caption: { default: "" },
      height: { default: 240 },
    },
  },
  {
    render: ({ block, editor }) => {
      const [open, setOpen] = useState(false);
      const [liveHeight, setLiveHeight] = useState<number | null>(null);
      const savedHeight = Number(block.props.height) || 240;
      useEffect(() => setLiveHeight(null), [savedHeight]);
      const height = liveHeight ?? savedHeight;
      const scene = useMemo(() => parseScene(block.props.scene), [block.props.scene]);
      const preview = String(block.props.preview ?? "");
      const src = useMemo(() => (preview.startsWith("<svg") ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(preview)}` : ""), [preview]);
      const caption = String(block.props.caption ?? "");

      return (
        <div className="vn-canvas-card" data-type="canvas" contentEditable={false}>
          <button
            type="button"
            className="vn-canvas-preview"
            style={{ height }}
            aria-label={scene.length ? "Mở bảng vẽ tự do" : "Mở bảng vẽ tự do (đang trống)"}
            onClick={() => setOpen(true)}
          >
            {src ? <img src={src} alt={caption || "Bản xem trước bảng vẽ"} /> : <span className="vn-hint">{scene.length ? "Bấm để mở bảng vẽ" : "Bảng vẽ trống — bấm để viết tay, vẽ hình, gõ chữ"}</span>}
          </button>
          <div className="vn-canvas-meta">
            <span>
              ✎ {caption || "Bảng vẽ tự do"} <span className="vn-hint">· {scene.length} đối tượng</span>
            </span>
            <button type="button" onClick={() => setOpen(true)}>
              ⤢ Mở toàn màn hình
            </button>
          </div>
          {editor.isEditable ? (
            <FrameResizeGrip height={height} fallback={240} min={120} max={1200} onLive={setLiveHeight} onCommit={(next) => editor.updateBlock(block, { props: { height: next } })} />
          ) : null}
          {open ? (
            <Suspense fallback={<div className="vn-canvas-studio vn-canvas-loading">Đang mở bảng vẽ…</div>}>
              <CanvasStudio
                initial={scene as never}
                editable={editor.isEditable}
                caption={caption}
                onCaption={(next) => editor.updateBlock(block, { props: { caption: next } })}
                files={parseFiles(block.props.files)}
                // Không có kho tệp (viết thử khi chưa đăng nhập) thì bảng vẽ không cho chèn ảnh.
                upload={editor.uploadFile ? (file) => editor.uploadFile!(file) as Promise<string> : undefined}
                onSave={(elements, nextPreview, nextFiles) =>
                  editor.updateBlock(block, { props: { scene: JSON.stringify(elements), preview: nextPreview, files: JSON.stringify(nextFiles) } })
                }
                onClose={() => setOpen(false)}
              />
            </Suspense>
          ) : null}
        </div>
      );
    },
  },
);
