import { useSyncExternalStore } from "react";

import type { SlashMenuController } from "../editor/slashMenu";

/** Danh sách lệnh gạch chéo. Chuột và bàn phím đi qua cùng một `controller`. */
export function SlashMenuView({ controller }: { controller: SlashMenuController }) {
  const state = useSyncExternalStore(controller.subscribe, controller.getState);
  if (!state.open) return null;

  return (
    <div
      className="vn-slash-menu"
      role="listbox"
      aria-label="Danh sách lệnh"
      style={
        state.rect
          ? { top: `${state.rect.bottom + 6}px`, left: `${state.rect.left}px` }
          : undefined
      }
    >
      {state.items.map((item, index) => (
        <button
          type="button"
          key={item.id}
          role="option"
          aria-selected={index === state.selected}
          data-command={item.id}
          className={index === state.selected ? "is-selected" : undefined}
          onMouseEnter={() => controller.select(index)}
          onMouseDown={(event) => {
            event.preventDefault();
            controller.commit(index);
          }}
        >
          <span className="vn-slash-label">{item.label}</span>
          <span className="vn-slash-hint">{item.hint}</span>
        </button>
      ))}
    </div>
  );
}
