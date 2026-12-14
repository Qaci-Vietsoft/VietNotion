import type { SuggestionMenuProps } from "@blocknote/react";
import { useEffect, useRef } from "react";

import type { SlashCommand } from "../editor/slashCommands";

/**
 * Danh sách lệnh gạch chéo.
 *
 * Toàn bộ cơ chế vẫn là của BlockNote: nó bắt dấu `/`, theo dõi truy vấn, lo điều hướng bàn
 * phím, đặt vị trí và đóng mở. Component này chỉ **vẽ** các mục — đúng chỗ cắm
 * `suggestionMenuComponent` mà BlockNote mở ra.
 *
 * Phải tự vẽ vì hai điều đặc tả đòi mà bản sẵn có của BlockNote không làm:
 *
 * 1. **Không có lệnh nào khớp thì danh sách đóng lại.** Bản sẵn có hiện một hộp
 *    "Không tìm thấy mục nào" và chỉ đóng sau ba ký tự nữa; đặc tả đòi đóng ngay. Ở đây không
 *    có mục thì không vẽ gì, nên không còn danh sách trên màn hình.
 * 2. **Nhóm mục theo đầu mục**, cho giống cách Notion chia "Văn bản / Danh sách / Khối / Chèn".
 *
 * Tự vẽ thì phải tự làm lại một việc bản sẵn có vẫn làm: **cuộn mục đang chọn vào khung
 * nhìn** khi người dùng bấm phím mũi tên. Thiếu bước này, bấm ↓ quá mục thứ sáu thì vệt chọn
 * chạy ra ngoài đáy danh sách mà danh sách đứng yên.
 */
export function SlashMenu({
  items,
  selectedIndex,
  onItemClick,
}: SuggestionMenuProps<SlashCommand>) {
  const menu = useRef<HTMLDivElement>(null);

  // Gọi trước lần `return null` bên dưới: hook phải chạy cùng một thứ tự ở mọi lần vẽ.
  useEffect(() => {
    const root = menu.current;
    if (!root || selectedIndex === undefined) return;
    const item = root.querySelector<HTMLElement>(`#bn-suggestion-menu-item-${selectedIndex}`);
    // `nearest` chỉ cuộn khi mục đã khuất, nên di chuột hay bấm trong vùng đang thấy thì
    // danh sách không giật. jsdom chưa có `scrollIntoView`, nên gọi có điều kiện.
    item?.scrollIntoView?.({ block: "nearest" });
    // Mục đầu nhóm: kéo cả đầu mục vào khung, kẻo quay lên mà vẫn không thấy tên nhóm.
    const label = item?.previousElementSibling;
    if (label?.classList.contains("vn-slash-group-label")) {
      (label as HTMLElement).scrollIntoView?.({ block: "nearest" });
    }
  }, [selectedIndex]);

  // Không khớp lệnh nào: đóng hẳn, chữ người dùng gõ vẫn là văn bản thường.
  if (items.length === 0) return null;

  // Giữ nguyên thứ tự `slashCommands`, chỉ chèn đầu mục khi sang nhóm khác.
  const rows: Array<{ group: string; items: Array<{ item: SlashCommand; index: number }> }> = [];
  items.forEach((item, index) => {
    const group = item.group ?? "";
    const last = rows[rows.length - 1];
    if (last && last.group === group) last.items.push({ item, index });
    else rows.push({ group, items: [{ item, index }] });
  });

  return (
    <div ref={menu} className="vn-slash-menu" id="bn-suggestion-menu" role="listbox">
      {rows.map((row) => (
        <div className="vn-slash-group" key={row.group}>
          {row.group ? <div className="vn-slash-group-label">{row.group}</div> : null}
          {row.items.map(({ item, index }) => (
            <div
              key={item.id}
              id={`bn-suggestion-menu-item-${index}`}
              className="vn-slash-item bn-suggestion-menu-item"
              role="option"
              aria-selected={index === selectedIndex}
              data-command={item.id}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => onItemClick?.(item)}
            >
              {item.icon}
              <span className="vn-slash-text">
                <span className="vn-slash-title">{item.title}</span>
                {item.subtext ? (
                  <span className="vn-slash-hint">{item.subtext}</span>
                ) : null}
              </span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
