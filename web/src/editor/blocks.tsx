import { createReactBlockSpec } from "@blocknote/react";
import { useEffect, useState } from "react";

import { renderMath } from "./mathRenderer";

/**
 * Hai kiểu khối của đợt MVP mà BlockNote không có sẵn: công thức và khối nhấn mạnh.
 *
 * Mọi kiểu còn lại (đoạn văn, tiêu đề, ba loại danh sách, trích dẫn, khối mã, khối gấp mở,
 * ảnh, bảng, đường kẻ) đều là khối sẵn có của BlockNote, nên ở đây không dựng lại.
 *
 * Tên kiểu và thuộc tính giữ đúng với `BLOCK_TYPES` phía máy chủ
 * (`crates/server/src/pages/blocks.rs`) để chuyển đổi hai chiều không mất gì.
 */

/** Chữ thuần của nội dung khối (`content: "plain"` là một mảng đoạn chữ). */
function sourceOf(content: unknown): string {
  if (typeof content === "string") return content;
  if (Array.isArray(content)) return content.map(sourceOf).join("");
  if (typeof content !== "object" || content === null) return "";
  const item = content as { text?: string; content?: unknown };
  return item.text ?? sourceOf(item.content);
}

type MathPreview = { html: string | null; error: string | null };

/**
 * Công thức LaTeX. Nội dung là văn bản thuần (`"plain"`), không nhận dấu nhấn mạnh — đúng như
 * máy chủ, nơi `props.latex` luôn bằng chính `content`.
 *
 * Bình thường khối hiện công thức đã dựng bằng KaTeX; bấm vào thì mở ô LaTeX để sửa (ô này luôn
 * nằm trong cây DOM vì BlockNote cần nó, chỉ bị ẩn khi không sửa). LaTeX sai thì báo lỗi ngay
 * tại khối và giữ ô nguyên văn mở sẵn; lỗi bị bắt trong khối nên không làm vỡ trang.
 */
function MathView({
  block,
  editor,
  contentRef,
}: {
  block: { id: string; content?: unknown };
  editor: {
    isEditable: boolean;
    focus: () => void;
    setTextCursorPosition: (b: never, p: "end") => void;
    getTextCursorPosition: () => { block: { id: string } };
    onSelectionChange: (callback: () => void) => (() => void) | void;
  };
  contentRef: (node: HTMLElement | null) => void;
}) {
  const source = sourceOf(block.content);
  const [editing, setEditing] = useState(false);
  const [preview, setPreview] = useState<MathPreview>({ html: null, error: null });

  useEffect(() => {
    if (source.trim() === "") {
      setPreview({ html: null, error: null });
      return undefined;
    }
    let cancelled = false;
    renderMath(source)
      .then((html) => !cancelled && setPreview({ html, error: null }))
      .catch((reason: unknown) => {
        if (cancelled) return;
        const message = reason instanceof Error ? reason.message : String(reason);
        setPreview({ html: null, error: message.replace(/^KaTeX parse error:\s*/, "") });
      });
    return () => {
      cancelled = true;
    };
  }, [source]);

  // Cả trang là một vùng soạn thảo duy nhất nên con trỏ rời khối không gây `blur`; phải nghe
  // việc đổi vùng chọn để biết khi nào người dùng đã sang khối khác.
  useEffect(() => {
    if (!editing) return undefined;
    const stop = editor.onSelectionChange(() => {
      if (editor.getTextCursorPosition().block.id !== block.id) setEditing(false);
    });
    return typeof stop === "function" ? stop : undefined;
  }, [editing, editor, block.id]);

  const showSource = editing || source.trim() === "" || preview.error !== null;
  return (
    <div
      className="vn-math"
      data-type="math-block"
      data-editing={showSource ? "true" : "false"}
    >
      <span className="vn-math-marker" aria-hidden="true">
        ƒ
      </span>
      <div className="vn-math-main">
        {!showSource && preview.html !== null && (
          <div
            className="vn-math-rendered"
            role="button"
            tabIndex={0}
            title="Bấm để sửa LaTeX"
            contentEditable={false}
            onClick={() => {
              if (!editor.isEditable) return;
              setEditing(true);
              setTimeout(() => {
                editor.setTextCursorPosition(block as never, "end");
                editor.focus();
              });
            }}
            dangerouslySetInnerHTML={{ __html: preview.html }}
          />
        )}
        <code className="vn-math-body" ref={contentRef} hidden={!showSource} />
        {preview.error !== null && (
          <p className="vn-math-error" role="alert" contentEditable={false}>
            Công thức LaTeX chưa đúng: {preview.error}
          </p>
        )}
      </div>
    </div>
  );
}

export const MathBlock = createReactBlockSpec(
  {
    type: "math",
    content: "plain",
    propSchema: {},
  },
  {
    render: ({ block, editor, contentRef }) => (
      <MathView block={block} editor={editor as never} contentRef={contentRef} />
    ),
  },
);

/** Bốn mức máy chủ chấp nhận, kèm biểu tượng hiện ở lề khối. */
export const CALLOUT_LEVELS = {
  note: { icon: "ℹ", label: "Thông tin" },
  warning: { icon: "⚠", label: "Cảnh báo" },
  danger: { icon: "⛔", label: "Nguy hiểm" },
  success: { icon: "✓", label: "Hoàn thành" },
} as const;

export type CalloutLevel = keyof typeof CALLOUT_LEVELS;

const LEVEL_ORDER = Object.keys(CALLOUT_LEVELS) as CalloutLevel[];

/**
 * Khối nhấn mạnh. `level` khớp bốn mức máy chủ chấp nhận; máy chủ tự thêm `background` và
 * `icon` khi lưu, nên ở đây chỉ giữ `level`.
 *
 * Bấm vào biểu tượng thì đổi sang mức kế tiếp — cách đổi mức duy nhất, giống Notion đổi màu
 * khối nhấn mạnh ngay tại khối thay vì mở hộp thoại.
 */
export const Callout = createReactBlockSpec(
  {
    type: "callout",
    content: "inline",
    propSchema: {
      level: { default: "note", values: LEVEL_ORDER },
    },
  },
  {
    render: ({ block, editor, contentRef }) => {
      const level = (block.props.level ?? "note") as CalloutLevel;
      const { icon, label } = CALLOUT_LEVELS[level] ?? CALLOUT_LEVELS.note;
      const next = LEVEL_ORDER[(LEVEL_ORDER.indexOf(level) + 1) % LEVEL_ORDER.length];
      return (
        <aside className="vn-callout" data-type="callout" data-level={level}>
          <button
            type="button"
            className="vn-callout-icon"
            title={`${label} — bấm để đổi mức`}
            aria-label={`Mức nhấn mạnh: ${label}. Bấm để đổi.`}
            contentEditable={false}
            onClick={() => {
              if (!editor.isEditable) return;
              editor.updateBlock(block, { props: { level: next } });
            }}
          >
            {icon}
          </button>
          <div className="vn-callout-body" ref={contentRef} />
        </aside>
      );
    },
  },
);
