import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";

import { isComposing } from "./ime";

/**
 * Kéo thả khối bằng tay nắm.
 *
 * Cách làm: mỗi khối ngoài cùng được gắn `data-block-pos` qua decoration, một tay nắm duy nhất
 * nổi lên theo khối đang trỏ chuột. Khi thả **trong** vùng tài liệu thì khối được chuyển; khi
 * thả **ra ngoài** vùng tài liệu thì không có bộ xử lý nào chạy, nên tài liệu không đổi — đó
 * chính là hành vi đặc tả đòi, không cần thêm đường hoàn tác.
 *
 * Mọi bộ xử lý đều bỏ qua khi bộ gõ đang ghép chữ.
 */

export const blockDragPluginKey = new PluginKey<DragState>("blockDrag");

export interface DragState {
  /** Vị trí đầu của khối đang được kéo, `null` khi không kéo gì. */
  fromPos: number | null;
  /** Ranh giới khối mà khối đang kéo sẽ rơi vào, `null` khi chưa trỏ vào vùng hợp lệ. */
  dropBoundary: number | null;
}

/** Vị trí đầu của từng khối ngoài cùng, theo thứ tự tài liệu. */
export function topLevelPositions(view: EditorView): number[] {
  const positions: number[] = [];
  view.state.doc.forEach((_node, offset) => positions.push(offset));
  return positions;
}

/**
 * Chuyển khối bắt đầu ở `fromPos` tới ranh giới `boundary`.
 *
 * `boundary` là vị trí **giữa hai khối** ngoài cùng (0 là trước khối đầu). Trả về `false` khi
 * không có gì phải làm — kể cả khi thả lại đúng chỗ cũ — nên tài liệu không sinh bước hoàn tác
 * vô nghĩa.
 */
export function moveBlock(view: EditorView, fromPos: number, boundary: number): boolean {
  const node = view.state.doc.nodeAt(fromPos);
  if (!node) return false;
  const endPos = fromPos + node.nodeSize;
  if (boundary === fromPos || boundary === endPos) return false;

  const tr = view.state.tr;
  tr.delete(fromPos, endPos);
  const target = tr.mapping.map(boundary, -1);
  tr.insert(target, node);
  view.dispatch(tr.scrollIntoView());
  return true;
}

function blockElement(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof globalThis.Node)) return null;
  const element = target instanceof HTMLElement ? target : target.parentElement;
  return element?.closest<HTMLElement>("[data-block-pos]") ?? null;
}

/** Ranh giới khối mà con trỏ đang chỉ tới: nửa trên của khối là trước, nửa dưới là sau. */
export function boundaryFromEvent(view: EditorView, event: DragEvent): number | null {
  const element = blockElement(event.target);
  if (!element || !view.dom.contains(element)) return null;
  const pos = Number(element.dataset.blockPos);
  if (!Number.isFinite(pos)) return null;
  const node = view.state.doc.nodeAt(pos);
  if (!node) return null;
  const rect = element.getBoundingClientRect();
  const below = event.clientY > rect.top + rect.height / 2;
  return below ? pos + node.nodeSize : pos;
}

export const BLOCK_MIME = "application/x-vietnotion-block";

export const BlockDrag = Extension.create({
  name: "blockDrag",
  addProseMirrorPlugins() {
    let handle: HTMLElement | null = null;
    let activePos: number | null = null;
    const state: DragState = { fromPos: null, dropBoundary: null };

    return [
      new Plugin<DragState>({
        key: blockDragPluginKey,
        state: {
          init: () => state,
          apply: () => state,
        },
        props: {
          decorations(editorState) {
            const decorations: Decoration[] = [];
            editorState.doc.forEach((node, offset, index) => {
              decorations.push(
                Decoration.node(offset, offset + node.nodeSize, {
                  "data-block-pos": String(offset),
                  "data-block-index": String(index),
                }),
              );
            });
            return DecorationSet.create(editorState.doc, decorations);
          },
          handleDOMEvents: {
            mouseover: (_view, event) => {
              const element = blockElement(event.target);
              activePos = element ? Number(element.dataset.blockPos) : null;
              if (handle) {
                handle.hidden = activePos === null;
                handle.dataset.blockPos = activePos === null ? "" : String(activePos);
                if (element) {
                  const rect = element.getBoundingClientRect();
                  handle.style.top = `${rect.top + window.scrollY}px`;
                }
              }
              return false;
            },
            dragover: (view, event) => {
              if (state.fromPos === null) return false;
              event.preventDefault();
              state.dropBoundary = boundaryFromEvent(view, event as DragEvent);
              return true;
            },
            drop: (view, event) => {
              if (state.fromPos === null) return false;
              event.preventDefault();
              const boundary =
                boundaryFromEvent(view, event as DragEvent) ?? state.dropBoundary;
              const from = state.fromPos;
              state.fromPos = null;
              state.dropBoundary = null;
              if (boundary === null) return true;
              moveBlock(view, from, boundary);
              return true;
            },
          },
        },
        view(view) {
          handle = document.createElement("div");
          handle.className = "vn-drag-handle";
          handle.draggable = true;
          handle.hidden = true;
          handle.setAttribute("role", "button");
          handle.setAttribute("aria-label", "Kéo khối");
          handle.dataset.testid = "vn-drag-handle";
          handle.textContent = "⠿";

          const onDragStart = (event: DragEvent) => {
            if (activePos === null || isComposing(view)) {
              event.preventDefault();
              return;
            }
            state.fromPos = activePos;
            state.dropBoundary = null;
            event.dataTransfer?.setData(BLOCK_MIME, String(activePos));
            if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
          };
          const onDragEnd = () => {
            state.fromPos = null;
            state.dropBoundary = null;
          };

          handle.addEventListener("dragstart", onDragStart);
          handle.addEventListener("dragend", onDragEnd);
          (view.dom.parentElement ?? document.body).appendChild(handle);

          return {
            destroy() {
              handle?.removeEventListener("dragstart", onDragStart);
              handle?.removeEventListener("dragend", onDragEnd);
              handle?.remove();
              handle = null;
            },
          };
        },
      }),
    ];
  },
});
