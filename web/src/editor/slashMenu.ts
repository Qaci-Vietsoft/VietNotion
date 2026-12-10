import { Extension, type Editor, type Range } from "@tiptap/core";
import Suggestion, { type SuggestionKeyDownProps } from "@tiptap/suggestion";

import { isComposing } from "./ime";
import { filterCommands, type SlashCommand } from "./slashCommands";

/** Trạng thái hiện của danh sách lệnh gạch chéo. */
export interface SlashMenuState {
  open: boolean;
  query: string;
  items: SlashCommand[];
  selected: number;
  /** Khung chữ nhật của đoạn `/truy vấn`, để đặt danh sách ngay dưới con trỏ. */
  rect: { top: number; left: number; bottom: number } | null;
}

const CLOSED: SlashMenuState = { open: false, query: "", items: [], selected: 0, rect: null };

/**
 * Kho trạng thái của danh sách lệnh, nằm ngoài React để plugin ProseMirror cập nhật được mà
 * không phải đi qua vòng dựng lại của React.
 */
export class SlashMenuController {
  private state: SlashMenuState = CLOSED;
  private listeners = new Set<() => void>();
  private editor: Editor | null = null;
  private range: Range | null = null;

  getState = (): SlashMenuState => this.state;

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  private set(next: SlashMenuState) {
    this.state = next;
    for (const listener of this.listeners) listener();
  }

  /** Mở hoặc cập nhật danh sách. Không lệnh nào khớp thì danh sách đóng lại. */
  update(editor: Editor, range: Range, query: string, rect: SlashMenuState["rect"]) {
    this.editor = editor;
    this.range = range;
    const items = filterCommands(query);
    if (items.length === 0) {
      this.set({ ...CLOSED, query });
      return;
    }
    const selected = Math.min(this.state.open ? this.state.selected : 0, items.length - 1);
    this.set({ open: true, query, items, selected, rect });
  }

  close() {
    this.range = null;
    this.set(CLOSED);
  }

  move(delta: number) {
    const { items, selected, open } = this.state;
    if (!open || items.length === 0) return;
    const next = (selected + delta + items.length) % items.length;
    this.set({ ...this.state, selected: next });
  }

  select(index: number) {
    this.set({ ...this.state, selected: index });
  }

  /** Chạy lệnh đang chọn. Trả về `false` khi không có gì để chạy. */
  commit(index = this.state.selected): boolean {
    const { items, open } = this.state;
    if (!open || !this.editor || !this.range) return false;
    const command = items[index];
    if (!command) return false;
    const editor = this.editor;
    const range = this.range;
    this.close();
    command.run(editor, range);
    return true;
  }
}

/**
 * Lệnh gạch chéo.
 *
 * Mọi phím đi qua [`isComposing`] trước: trong lúc bộ gõ ghép chữ, kể cả Enter chốt lựa chọn
 * trong bảng chữ của bộ gõ, danh sách không nhận phím nào — Enter thuộc về bộ gõ.
 */
export function createSlashCommand(controller: SlashMenuController): Extension {
  return Extension.create({
    name: "slashCommand",
    addProseMirrorPlugins() {
      const editor = this.editor;
      return [
        Suggestion({
          editor,
          char: "/",
          startOfLine: true,
          allowSpaces: false,
          items: ({ query }) => filterCommands(query),
          command: () => {
            /* Việc chạy lệnh do controller lo, để phím và chuột đi cùng một đường. */
          },
          render: () => ({
            onStart: (props) => {
              const rect = props.clientRect?.();
              controller.update(
                editor,
                props.range,
                props.query,
                rect ? { top: rect.top, left: rect.left, bottom: rect.bottom } : null,
              );
            },
            onUpdate: (props) => {
              const rect = props.clientRect?.();
              controller.update(
                editor,
                props.range,
                props.query,
                rect ? { top: rect.top, left: rect.left, bottom: rect.bottom } : null,
              );
            },
            onExit: () => controller.close(),
            onKeyDown: ({ event, view }: SuggestionKeyDownProps) => {
              // Lá chắn bộ gõ: trong lúc ghép chữ không phím nào thuộc về danh sách lệnh.
              if (isComposing(view)) return false;
              if (!controller.getState().open) return false;
              if (event.key === "ArrowDown") {
                controller.move(1);
                return true;
              }
              if (event.key === "ArrowUp") {
                controller.move(-1);
                return true;
              }
              if (event.key === "Enter" || event.key === "Tab") {
                return controller.commit();
              }
              if (event.key === "Escape") {
                controller.close();
                return true;
              }
              return false;
            },
          }),
        }),
      ];
    },
  });
}
