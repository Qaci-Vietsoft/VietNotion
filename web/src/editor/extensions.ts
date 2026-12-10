import type { Extensions } from "@tiptap/core";
import Placeholder from "@tiptap/extension-placeholder";
import Table from "@tiptap/extension-table";
import TableCell from "@tiptap/extension-table-cell";
import TableHeader from "@tiptap/extension-table-header";
import TableRow from "@tiptap/extension-table-row";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import StarterKit from "@tiptap/starter-kit";

import { BlockDrag } from "./blockDrag";
import { VietnameseIme } from "./ime";
import { MarkdownPaste } from "./markdownPaste";
import { Callout, ImageBlock, MathBlock, ToggleBlock } from "./nodes";
import { createSlashCommand, SlashMenuController } from "./slashMenu";

/**
 * Bộ extension của trình soạn thảo.
 *
 * Thứ tự có ý nghĩa: [`VietnameseIme`] đứng đầu để plugin lá chắn bộ gõ ghi nhận
 * `compositionstart` trước khi bất kỳ bộ xử lý nào khác đọc trạng thái đó.
 */
export function buildExtensions(controller: SlashMenuController): Extensions {
  return [
    VietnameseIme,
    StarterKit.configure({
      // Gõ tắt Markdown của StarterKit đã tự bỏ qua khi `view.composing` bật.
      codeBlock: { HTMLAttributes: { class: "vn-code" } },
    }),
    TaskList,
    TaskItem.configure({ nested: true }),
    Table.configure({ resizable: false }),
    TableRow,
    TableHeader,
    TableCell,
    MathBlock,
    Callout,
    ToggleBlock,
    ImageBlock,
    MarkdownPaste,
    BlockDrag,
    createSlashCommand(controller),
    Placeholder.configure({
      placeholder: 'Gõ "/" để mở danh sách lệnh…',
    }),
  ];
}
