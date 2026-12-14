import type { ExtensionFactoryInstance } from "@blocknote/core";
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
 * nếu không chặn thì Enter chốt chữ của bộ gõ sẽ tách khối đang soạn.
 */
export function keyBelongsToIme(view: EditorView, event: KeyboardEvent): boolean {
  // Chỉ phím chốt mới thuộc về bộ gõ. Chặn mọi phím trong lúc ghép chữ là quá tay: Telex và
  // VNI không dùng bảng chọn ứng viên nên mũi tên không phải của bộ gõ, mà chặn mũi tên thì
  // không di chuyển được trong danh sách lệnh gạch chéo — đúng lỗi người dùng gặp.
  if (!COMMIT_KEYS.has(event.key)) return false;
  if (event.isComposing) return true;
  const state = states.get(view);
  if (state?.composing || view.composing) return true;
  if (!state) return false;
  return Date.now() - state.endedAt < COMPOSITION_TAIL_MS;
}

/**
 * Gắn bộ bắt phím của lá chắn lên `root`.
 *
 * `root` **phải** là `Document` (hoặc `ShadowRoot`) chứa khung soạn thảo, không bao giờ là phần
 * tử cha của `view.dom`: cả `EditorContent` của TipTap React lẫn `BlockNoteView` đều dời
 * `view.dom` sang chỗ khác sau khi plugin đã dựng, nên phần tử cha lúc dựng có thể không còn là
 * tổ tiên của khung soạn thảo nữa. Một lần gắn sai như thế từng xanh hết bài kiểm mà vỡ Telex
 * trong ứng dụng thật.
 *
 * Chặn ở pha "capture" trên `root`, tức là **trước** mọi bộ xử lý `keydown` nằm sâu hơn — cả
 * bộ xử lý ProseMirror gắn trên `view.dom`, cả bộ điều hướng bàn phím của danh sách lệnh
 * BlockNote (gắn capture trên chính phần tử khung soạn thảo). Capture trên tổ tiên luôn chạy
 * trước capture trên con, không phụ thuộc thứ tự đăng ký.
 *
 * Chỉ gọi `stopImmediatePropagation`, **không** gọi `preventDefault`: ngăn mặc định sẽ làm bộ
 * gõ không chốt được chữ.
 */
export function attachImeGuard(
  view: EditorView,
  root: Document | ShadowRoot,
  signal?: AbortSignal,
): () => void {
  const guard = (event: Event) => {
    const target = event.target;
    if (!(target instanceof globalThis.Node) || !view.dom.contains(target)) return;
    if (keyBelongsToIme(view, event as KeyboardEvent)) {
      event.stopImmediatePropagation();
    }
  };
  root.addEventListener("keydown", guard, true);
  root.addEventListener("keypress", guard, true);
  const detach = () => {
    root.removeEventListener("keydown", guard, true);
    root.removeEventListener("keypress", guard, true);
  };
  signal?.addEventListener("abort", detach, { once: true });
  return detach;
}

/**
 * Plugin ghi nhận trạng thái ghép chữ. Tách khỏi việc gắn bộ bắt phím vì hai việc sống ở hai
 * nơi khác nhau: trạng thái đi theo `EditorView`, còn bộ bắt phím đi theo `Document`.
 */
export function imeGuardPlugin(): Plugin {
  return new Plugin({
    key: imeGuardPluginKey,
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
 * Lá chắn bộ gõ dưới dạng extension của BlockNote.
 *
 * `mount` của BlockNote đưa sẵn `root` — đúng thứ cần gắn bộ bắt phím vào — và một
 * `AbortSignal` để tháo ra, nên không còn chỗ nào phải đoán phần tử cha.
 */
export const VietnameseIme: ExtensionFactoryInstance = ({ editor }) => ({
  key: "vietnameseIme",
  prosemirrorPlugins: [imeGuardPlugin()],
  mount: ({ root, signal }) => {
    attachImeGuard(editor.prosemirrorView, root, signal);
  },
});
