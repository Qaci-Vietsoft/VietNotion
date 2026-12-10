import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";

/**
 * Lá chắn cho bộ gõ tiếng Việt (Telex, VNI).
 *
 * Trong lúc bộ gõ đang ghép chữ, trình duyệt vẫn bắn `keydown` cho những phím thuộc về việc
 * ghép chữ — kể cả Enter khi người dùng chọn trong bảng chữ của bộ gõ. Nếu danh sách lệnh gạch
 * chéo hay phím tắt Markdown phản ứng với những phím đó thì gõ "nhập" hay "được" sẽ hỏng.
 *
 * Module này giữ **đúng một** chỗ trả lời câu hỏi "có đang ghép chữ không". Mọi bộ xử lý phím
 * của ứng dụng phải hỏi [`isComposing`] trước khi làm bất cứ việc gì.
 *
 * Không dựa vào `view.composing` của ProseMirror một mình vì cờ đó được dọn ngay ở
 * `compositionend`, còn `keydown` chốt lựa chọn của bộ gõ có thể tới **sau** sự kiện đó vài
 * mili giây. Nên ở đây cờ còn bật thêm [`COMPOSITION_TAIL_MS`] sau khi ghép chữ kết thúc.
 */

/** Thời gian còn coi là "vừa ghép chữ xong" sau `compositionend`. */
export const COMPOSITION_TAIL_MS = 50;

type ImeState = { composing: boolean; endedAt: number };

const states = new WeakMap<EditorView, ImeState>();

function stateFor(view: EditorView): ImeState {
  let state = states.get(view);
  if (!state) {
    state = { composing: false, endedAt: -Infinity };
    states.set(view, state);
  }
  return state;
}

/** `true` khi bộ gõ đang ghép chữ, hoặc vừa ghép xong trong gang tấc. */
export function isComposing(view: EditorView): boolean {
  const state = states.get(view);
  const own = state
    ? state.composing || Date.now() - state.endedAt < COMPOSITION_TAIL_MS
    : false;
  return own || view.composing;
}

/** Chỉ dùng trong bài kiểm: xóa dấu vết ghép chữ của một khung soạn thảo. */
export function resetImeState(view: EditorView): void {
  states.delete(view);
}

export const imeGuardPluginKey = new PluginKey("vietnameseImeGuard");

/**
 * Những phím mà bộ gõ dùng để chốt lựa chọn trong bảng chữ. Ngay sau `compositionend` các phím
 * này vẫn phải thuộc về bộ gõ, nên còn bị chặn thêm [`COMPOSITION_TAIL_MS`]; các phím khác thì
 * không, để người gõ nhanh không mất phím Backspace hay mũi tên.
 */
const COMMIT_KEYS = new Set(["Enter", "Tab", "Escape", "NumpadEnter"]);

/**
 * Phím này có thuộc về bộ gõ không?
 *
 * `prosemirror-view` (bản 1.x hiện tại) **không** tự bỏ qua `keydown` trong lúc ghép chữ, nên
 * nếu không chặn thì Enter chốt chữ của bộ gõ sẽ chạy `splitBlock` và tách khối đang soạn.
 */
export function keyBelongsToIme(view: EditorView, event: KeyboardEvent): boolean {
  if (event.isComposing) return true;
  const state = states.get(view);
  if (state?.composing || view.composing) return true;
  if (!state) return false;
  return COMMIT_KEYS.has(event.key) && Date.now() - state.endedAt < COMPOSITION_TAIL_MS;
}

export function imeGuardPlugin(): Plugin {
  return new Plugin({
    key: imeGuardPluginKey,
    view(view) {
      // Chặn ở pha "capture" trên `document`, tức là **trước** bộ xử lý `keydown` mà
      // ProseMirror gắn trên chính `view.dom`, và chỉ dừng lan truyền — không gọi
      // `preventDefault`, vì ngăn mặc định sẽ làm bộ gõ không chốt được chữ.
      //
      // Phải là `document`, không phải phần tử cha: `EditorContent` của TipTap React dời
      // `view.dom` sang chỗ khác sau khi plugin đã dựng, nên phần tử cha lúc này có thể
      // không còn là tổ tiên của khung soạn thảo nữa.
      const host: Document = view.dom.ownerDocument;
      const guard = (event: Event) => {
        const target = event.target;
        if (!(target instanceof globalThis.Node) || !view.dom.contains(target)) return;
        if (keyBelongsToIme(view, event as KeyboardEvent)) {
          event.stopImmediatePropagation();
        }
      };
      host.addEventListener("keydown", guard, true);
      host.addEventListener("keypress", guard, true);
      return {
        destroy() {
          host.removeEventListener("keydown", guard, true);
          host.removeEventListener("keypress", guard, true);
        },
      };
    },
    props: {
      handleDOMEvents: {
        compositionstart: (view) => {
          const state = stateFor(view);
          state.composing = true;
          return false;
        },
        compositionupdate: (view) => {
          stateFor(view).composing = true;
          return false;
        },
        compositionend: (view) => {
          const state = stateFor(view);
          state.composing = false;
          state.endedAt = Date.now();
          return false;
        },
      },
    },
  });
}

/**
 * Cắm lá chắn bộ gõ vào TipTap. Đặt extension này **trước** các extension khác để plugin của
 * nó chạy sớm trong chuỗi xử lý sự kiện.
 */
export const VietnameseIme = Extension.create({
  name: "vietnameseIme",
  addProseMirrorPlugins() {
    return [imeGuardPlugin()];
  },
});
