import type { EditorView } from "@tiptap/pm/view";

/**
 * Một bộ dàn trang tối thiểu cho jsdom.
 *
 * jsdom không dàn trang: mọi `getBoundingClientRect` đều là số không, và không có
 * `elementFromPoint` hay `caretRangeFromPoint`. Mà kéo thả khối thì **phải** có toạ độ: cả con
 * trỏ thả của BlockNote lẫn `posAtCoords` của ProseMirror đều hỏi "ở điểm này có gì".
 *
 * Nên ở đây gán cho mỗi khối một ô cao [`BLOCK_HEIGHT`] px xếp dọc, rồi trả lời ba câu hỏi đó
 * từ chính các ô ấy. Nhờ vậy bài kiểm chạy **đúng mã kéo thả của BlockNote**, không phải một
 * bản mô phỏng: nếu BlockNote không chuyển khối thì bài kiểm đỏ.
 *
 * Đây vẫn là một bản dàn trang giả. Nó chứng minh khối có chuyển và chuyển tới đâu, chứ không
 * chứng minh được chuyện hiện hình (tay nắm nằm đúng chỗ, con trỏ thả vẽ đúng vạch) — phần đó
 * phải xem bằng mắt trong trình duyệt thật.
 */

export const BLOCK_HEIGHT = 100;
const BLOCK_WIDTH = 400;

function rectOf(top: number, height: number): DOMRect {
  const rect = {
    top,
    bottom: top + height,
    height,
    left: 0,
    right: BLOCK_WIDTH,
    width: BLOCK_WIDTH,
    x: 0,
    y: top,
  };
  return { ...rect, toJSON: () => ({ ...rect }) } as DOMRect;
}

/** Các khối ngoài cùng trong DOM, theo thứ tự tài liệu. */
function topLevelElements(view: EditorView): HTMLElement[] {
  return Array.from(
    view.dom.querySelectorAll<HTMLElement>(":scope > .bn-block-group > .bn-block-outer"),
  );
}

export interface LayoutStub {
  /** Khung chữ nhật đã gán cho khối ngoài cùng thứ `index`. */
  rect: (index: number) => DOMRect;
  /** Toạ độ y ở nửa trên của khối thứ `index` (thả vào đây là chèn **trước** khối). */
  topHalf: (index: number) => number;
  /** Toạ độ y ở nửa dưới của khối thứ `index` (thả vào đây là chèn **sau** khối). */
  bottomHalf: (index: number) => number;
  /** Toạ độ y nằm hẳn ngoài vùng tài liệu, xa hơn lề thả của BlockNote. */
  farOutside: () => number;
  release: () => void;
}

/**
 * Gán toạ độ cho các khối hiện có và cắm ba API điểm → phần tử vào `document`.
 *
 * Gọi lại sau mỗi lần tài liệu đổi cấu trúc, vì danh sách khối đã khác.
 */
export function stubLayout(view: EditorView): LayoutStub {
  const doc = view.dom.ownerDocument;
  const blocks = topLevelElements(view);
  const assigned = new Map<Element, DOMRect>();

  blocks.forEach((block, index) => {
    const rect = rectOf(index * BLOCK_HEIGHT, BLOCK_HEIGHT);
    assigned.set(block, rect);
    // Mọi phần tử con nằm trong cùng một ô với khối: đủ cho việc tìm theo điểm.
    block.querySelectorAll("*").forEach((child) => assigned.set(child, rect));
  });
  const total = blocks.length * BLOCK_HEIGHT;
  assigned.set(view.dom, rectOf(0, total));
  const group = view.dom.querySelector(":scope > .bn-block-group");
  if (group) assigned.set(group, rectOf(0, total));

  const patched: Array<{ element: Element; original: () => DOMRect }> = [];
  for (const [element, rect] of assigned) {
    const original = element.getBoundingClientRect.bind(element);
    patched.push({ element, original });
    Object.defineProperty(element, "getBoundingClientRect", {
      configurable: true,
      writable: true,
      value: () => rect,
    });
  }

  // Con trỏ thả của BlockNote vẽ vạch bằng cách `offsetParent.appendChild(...)` và chia cho
  // `offsetWidth`/`offsetHeight`. jsdom trả `null` và `0`, nên vạch kia làm vỡ cả chuỗi xử lý
  // `dragover` — kể cả phần quyết định điểm thả. Ba thuộc tính này lấp đúng chỗ đó.
  const htmlProto = globalThis.HTMLElement.prototype;
  const offsetProps = ["offsetParent", "offsetWidth", "offsetHeight"] as const;
  const savedOffsets = offsetProps.map((name) => ({
    name,
    descriptor: Object.getOwnPropertyDescriptor(htmlProto, name),
  }));
  Object.defineProperty(htmlProto, "offsetParent", {
    configurable: true,
    get(this: HTMLElement) {
      return this === doc.body ? null : (doc.body as HTMLElement);
    },
  });
  Object.defineProperty(htmlProto, "offsetWidth", {
    configurable: true,
    get(this: HTMLElement) {
      return assigned.get(this)?.width ?? BLOCK_WIDTH;
    },
  });
  Object.defineProperty(htmlProto, "offsetHeight", {
    configurable: true,
    get(this: HTMLElement) {
      return assigned.get(this)?.height ?? BLOCK_HEIGHT;
    },
  });

  const hit = (x: number, y: number): { element: HTMLElement; rect: DOMRect } | null => {
    // Khối sâu nhất chứa điểm: duyệt khối ngoài cùng rồi lấy phần tử chữ bên trong.
    for (const block of blocks) {
      const rect = assigned.get(block)!;
      if (y < rect.top || y >= rect.bottom || x < rect.left || x >= rect.right) continue;
      const inner = block.querySelector<HTMLElement>(".bn-inline-content");
      return { element: inner ?? block, rect };
    }
    return null;
  };

  const previousElementFromPoint = doc.elementFromPoint;
  const previousCaretRange = (
    doc as Document & { caretRangeFromPoint?: unknown }
  ).caretRangeFromPoint;

  Object.defineProperty(doc, "elementFromPoint", {
    configurable: true,
    writable: true,
    value: (x: number, y: number) => hit(x, y)?.element ?? null,
  });

  Object.defineProperty(doc, "caretRangeFromPoint", {
    configurable: true,
    writable: true,
    value: (x: number, y: number) => {
      const found = hit(x, y);
      if (!found) return null;
      const text = found.element.firstChild;
      const range = doc.createRange();
      if (text && text.nodeType === globalThis.Node.TEXT_NODE) {
        // Nửa trên của khối → đầu chữ, nửa dưới → cuối chữ. Đó là cách `posAtCoords` biết
        // điểm thả nằm trước hay sau nội dung khối.
        const below = y > found.rect.top + found.rect.height / 2;
        const offset = below ? (text.textContent?.length ?? 0) : 0;
        range.setStart(text, offset);
        range.setEnd(text, offset);
      } else {
        range.selectNodeContents(found.element);
        range.collapse(true);
      }
      return range;
    },
  });

  // `caretPositionFromPoint` mới hơn và được ProseMirror hỏi trước; bỏ hẳn để nó dùng
  // `caretRangeFromPoint` ở trên.
  const previousCaretPosition = (
    doc as Document & { caretPositionFromPoint?: unknown }
  ).caretPositionFromPoint;
  Object.defineProperty(doc, "caretPositionFromPoint", {
    configurable: true,
    writable: true,
    value: undefined,
  });

  return {
    rect: (index) => rectOf(index * BLOCK_HEIGHT, BLOCK_HEIGHT),
    topHalf: (index) => index * BLOCK_HEIGHT + BLOCK_HEIGHT * 0.25,
    bottomHalf: (index) => index * BLOCK_HEIGHT + BLOCK_HEIGHT * 0.75,
    // Lề thả mặc định của BlockNote là 250px quanh khung soạn thảo, nên phải ra xa hơn thế.
    farOutside: () => total + 1000,
    release: () => {
      for (const { name, descriptor } of savedOffsets) {
        if (descriptor) Object.defineProperty(htmlProto, name, descriptor);
        else delete (htmlProto as unknown as Record<string, unknown>)[name];
      }
      for (const { element, original } of patched) {
        Object.defineProperty(element, "getBoundingClientRect", {
          configurable: true,
          writable: true,
          value: original,
        });
      }
      Object.defineProperty(doc, "elementFromPoint", {
        configurable: true,
        writable: true,
        value: previousElementFromPoint,
      });
      Object.defineProperty(doc, "caretRangeFromPoint", {
        configurable: true,
        writable: true,
        value: previousCaretRange,
      });
      Object.defineProperty(doc, "caretPositionFromPoint", {
        configurable: true,
        writable: true,
        value: previousCaretPosition,
      });
    },
  };
}
