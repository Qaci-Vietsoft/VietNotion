import { createReactBlockSpec } from "@blocknote/react";

/**
 * Hai kiểu khối của đợt MVP mà BlockNote không có sẵn: công thức và khối nhấn mạnh.
 *
 * Mọi kiểu còn lại (đoạn văn, tiêu đề, ba loại danh sách, trích dẫn, khối mã, khối gấp mở,
 * ảnh, bảng, đường kẻ) đều là khối sẵn có của BlockNote, nên ở đây không dựng lại.
 *
 * Tên kiểu và thuộc tính giữ đúng với `BLOCK_TYPES` phía máy chủ
 * (`crates/server/src/pages/blocks.rs`) để chuyển đổi hai chiều không mất gì.
 */

/**
 * Công thức LaTeX. Nội dung là văn bản thuần (`"plain"`), không nhận dấu nhấn mạnh — đúng như
 * máy chủ, nơi `props.latex` luôn bằng chính `content`.
 */
export const MathBlock = createReactBlockSpec(
  {
    type: "math",
    content: "plain",
    propSchema: {},
  },
  {
    render: ({ contentRef }) => (
      <div className="vn-math" data-type="math-block">
        <span className="vn-math-marker" aria-hidden="true">
          ƒ
        </span>
        <code className="vn-math-body" ref={contentRef} />
      </div>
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
