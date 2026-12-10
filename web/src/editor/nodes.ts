import { Node, mergeAttributes } from "@tiptap/core";

/**
 * Các kiểu khối của đợt MVP mà StarterKit không có sẵn: công thức, khối nhấn mạnh, khối gấp mở
 * và khối ảnh. Tên kiểu và thuộc tính giữ đúng với `BLOCK_TYPES` phía máy chủ
 * (`crates/server/src/pages/blocks.rs`) để chuyển đổi hai chiều không mất gì.
 */

/** Công thức LaTeX. Nội dung là văn bản thuần, không nhận dấu nhấn mạnh. */
export const MathBlock = Node.create({
  name: "mathBlock",
  group: "block",
  content: "text*",
  marks: "",
  code: true,
  defining: true,
  parseHTML() {
    return [{ tag: 'div[data-type="math-block"]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return [
      "div",
      mergeAttributes(HTMLAttributes, { "data-type": "math-block", class: "vn-math" }),
      0,
    ];
  },
});

const CALLOUT_LEVELS = ["note", "warning", "danger", "success"] as const;

/** Khối nhấn mạnh. `level` khớp bốn mức máy chủ chấp nhận. */
export const Callout = Node.create({
  name: "callout",
  group: "block",
  content: "block+",
  defining: true,
  addAttributes() {
    return {
      level: {
        default: "note",
        parseHTML: (element) => {
          const level = element.getAttribute("data-level") ?? "note";
          return (CALLOUT_LEVELS as readonly string[]).includes(level) ? level : "note";
        },
        renderHTML: (attributes) => ({ "data-level": attributes.level }),
      },
    };
  },
  parseHTML() {
    return [{ tag: 'aside[data-type="callout"]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return [
      "aside",
      mergeAttributes(HTMLAttributes, { "data-type": "callout", class: "vn-callout" }),
      0,
    ];
  },
});

/** Khối gấp mở: khối duy nhất chứa được khối con, đúng như máy chủ quy định. */
export const ToggleBlock = Node.create({
  name: "toggleBlock",
  group: "block",
  content: "block+",
  defining: true,
  addAttributes() {
    return {
      collapsed: {
        default: false,
        parseHTML: (element) => element.getAttribute("data-collapsed") === "true",
        renderHTML: (attributes) => ({ "data-collapsed": String(attributes.collapsed) }),
      },
    };
  },
  parseHTML() {
    return [{ tag: 'div[data-type="toggle"]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return [
      "div",
      mergeAttributes(HTMLAttributes, { "data-type": "toggle", class: "vn-toggle" }),
      0,
    ];
  },
});

/**
 * Khối ảnh. `attachment` là định danh tệp trong kho tệp; nội dung trang chỉ giữ tham chiếu,
 * không bao giờ giữ dữ liệu ảnh (máy chủ từ chối `data:`).
 */
export const ImageBlock = Node.create({
  name: "imageBlock",
  group: "block",
  atom: true,
  draggable: true,
  addAttributes() {
    return {
      attachment: { default: null },
      alt: { default: "" },
    };
  },
  parseHTML() {
    return [{ tag: 'figure[data-type="image-block"]' }];
  },
  renderHTML({ HTMLAttributes }) {
    const attachment = HTMLAttributes.attachment as string | null;
    const alt = (HTMLAttributes.alt as string) ?? "";
    if (!attachment) {
      return [
        "figure",
        { "data-type": "image-block", class: "vn-image vn-image-empty" },
        ["span", {}, "Khối ảnh — chưa chọn tệp"],
      ];
    }
    return [
      "figure",
      mergeAttributes(
        { "data-type": "image-block", class: "vn-image" },
        { "data-attachment": attachment },
      ),
      ["img", { src: `/api/attachments/${attachment}`, alt }],
    ];
  },
});
