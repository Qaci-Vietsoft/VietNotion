import { BlockNoteView } from "@blocknote/mantine";
import { SuggestionMenuController } from "@blocknote/react";

import type { VietNotionEditor } from "../editor/createEditor";
import { filterCommands, slashCommands, type SlashCommand } from "../editor/slashCommands";
import { SlashMenu } from "./SlashMenu";

/**
 * Mặt soạn thảo: khung BlockNote cùng danh sách lệnh gạch chéo của VietNotion.
 *
 * Tay nắm kéo thả, menu lề, thanh định dạng, menu bảng và con trỏ thả đều là của BlockNote,
 * nên ở đây không khai gì thêm — đúng lý do đổi sang BlockNote.
 *
 * Tách khỏi `PageEditor` để bài kiểm dựng được đúng mặt soạn thảo này mà không phải dựng cả
 * phần gọi API, lưu và xuất tệp.
 */
export function EditorSurface({
  editor,
  className,
  editable = true,
}: {
  editor: VietNotionEditor;
  className?: string;
  /** Tắt khi người xem chỉ có quyền xem hoặc nhận xét: máy chủ sẽ từ chối mọi lần lưu. */
  editable?: boolean;
}) {
  return (
    <BlockNoteView
      editor={editor}
      className={className}
      editable={editable}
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
        getItems={async (query) => filterCommands(query, slashCommands(editor))}
        suggestionMenuComponent={SlashMenu}
      />
    </BlockNoteView>
  );
}
