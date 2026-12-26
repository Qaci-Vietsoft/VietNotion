import { BlockNoteView } from "@blocknote/mantine";
import { SuggestionMenuController } from "@blocknote/react";
import { useEffect, useRef } from "react";

import type { VietNotionEditor } from "../editor/createEditor";
import { mentionItems, type MentionSource } from "../editor/mentionItems";
import { filterCommands, slashCommands, type SlashCommand } from "../editor/slashCommands";
import { SlashMenu } from "./SlashMenu";
import { useTheme } from "../theme";

/**
 * Mặt soạn thảo: khung BlockNote cùng danh sách lệnh gạch chéo của VietNotion.
 *
 * Tay nắm kéo thả, menu lề, thanh định dạng, menu bảng và con trỏ thả đều là của BlockNote,
 * nên ở đây không khai gì thêm — đúng lý do đổi sang BlockNote.
 *
 * Tách khỏi `PageEditor` để bài kiểm dựng được đúng mặt soạn thảo này mà không phải dựng cả
 * phần gọi API, lưu và xuất tệp.
 */
/**
 * Ô tích của "việc cần làm" do BlockNote vẽ không có tên, nên trình đọc màn hình chỉ đọc "ô đánh
 * dấu". Gắn tên theo chữ của dòng đó: "Đánh dấu xong: Mua sữa".
 */
export function labelCheckboxes(root: HTMLElement): void {
  for (const box of root.querySelectorAll<HTMLInputElement>('[data-content-type="checkListItem"] input[type="checkbox"]')) {
    const text = box.closest(".bn-block-content")?.textContent?.trim() ?? "";
    const label = text ? `Đánh dấu xong: ${text.slice(0, 80)}` : "Đánh dấu xong";
    if (box.getAttribute("aria-label") !== label) box.setAttribute("aria-label", label);
  }
}

export function EditorSurface({
  editor,
  className,
  editable = true,
  mentions,
  onOpenPage,
  commands,
}: {
  editor: VietNotionEditor;
  /** Danh sách lệnh gạch chéo thay cho danh sách đầy đủ (viết thử khi chưa đăng nhập dùng bản rút gọn). */
  commands?: (editor: VietNotionEditor) => SlashCommand[];
  className?: string;
  /** Nguồn gợi ý khi gõ `@` (nhắc tên, liên kết trang). Không có thì `@` là chữ thường. */
  mentions?: MentionSource;
  /** Bấm một liên kết trang (`#page-N`) trong nội dung thì mở trang đó thay vì nhảy neo. */
  onOpenPage?: (page: number) => void;
  /** Tắt khi người xem chỉ có quyền xem hoặc nhận xét: máy chủ sẽ từ chối mọi lần lưu. */
  editable?: boolean;
}) {
  const { effective: theme } = useTheme();
  const wrap = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const root = wrap.current;
    if (!root || typeof MutationObserver === "undefined") return undefined;
    let frame = 0;
    const update = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => labelCheckboxes(root));
    };
    update();
    // Chỉ theo dõi chữ và khối thêm/bớt, không theo dõi thuộc tính, nên việc gắn nhãn không tự kích lại.
    const observer = new MutationObserver(update);
    observer.observe(root, { childList: true, subtree: true, characterData: true });
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, []);
  return (
    <div
      ref={wrap}
      className="vn-editor-wrap"
      onClickCapture={(event) => {
        const anchor = (event.target as HTMLElement).closest?.("a[href^='#page-']");
        const id = Number(anchor?.getAttribute("href")?.slice("#page-".length));
        if (anchor && id && onOpenPage) {
          event.preventDefault();
          onOpenPage(id);
        }
      }}
    >
    <BlockNoteView
      editor={editor}
      className={className}
      editable={editable}
      // Theo nút Giao diện của VietNotion, không theo máy: chọn Sáng trên máy để chế độ tối thì
      // trình soạn thảo cũng sáng.
      theme={theme}
      // Danh sách lệnh sẵn có bị tắt để thay bằng danh sách của VietNotion: nhãn tiếng Việt và
      // lọc được khi gõ không dấu.
      slashMenu={false}
      // Bộ chọn biểu tượng cảm xúc không thuộc đợt MVP. Tắt đi còn vì nó mở ra khi gõ `:`
      // liền một chữ — một cửa sổ bật lên không ai đặt hàng, ngay giữa lúc soạn tiếng Việt.
      // (`@blocknote/core/emoji-data` đã được alias sang stub rỗng trong `vite.config.ts`
      // để tránh kéo 24 chunk ngôn ngữ emoji vào thư mục tĩnh.)
      emojiPicker={false}
      data-testid="vn-editor"
    >
      <SuggestionMenuController<(query: string) => Promise<SlashCommand[]>>
        triggerCharacter="/"
        getItems={async (query) => filterCommands(query, (commands ?? slashCommands)(editor))}
        suggestionMenuComponent={SlashMenu}
      />
      {mentions ? (
        <SuggestionMenuController triggerCharacter="@" getItems={(query) => mentionItems(editor, mentions, query)} />
      ) : null}
    </BlockNoteView>
    </div>
  );
}
