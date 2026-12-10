/**
 * Hồi quy cho một lỗi thật: lá chắn bộ gõ từng gắn bộ bắt phím lên **phần tử cha** của
 * `view.dom`. Trong bài kiểm dựng tay thì đúng, nhưng `EditorContent` của TipTap React dời
 * `view.dom` sang nơi khác sau khi plugin đã dựng, nên ở ứng dụng thật phần tử cha ấy không
 * còn là tổ tiên của khung soạn thảo và Enter trong lúc ghép chữ lại tách khối.
 *
 * Vì vậy bài kiểm này dựng trình soạn thảo **qua React**, đúng như ứng dụng.
 */
import { EditorContent, useEditor } from "@tiptap/react";
import { useEffect } from "react";
import type { Editor } from "@tiptap/core";
import { render, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";

import { buildExtensions } from "./extensions";
import { SlashMenuController } from "./slashMenu";

function Host({ onReady }: { onReady: (editor: Editor) => void }) {
  const controller = new SlashMenuController();
  const editor = useEditor({
    extensions: buildExtensions(controller),
    content: "<p>nh</p>",
  });
  useEffect(() => {
    if (editor) onReady(editor);
  }, [editor, onReady]);
  return (
    <div className="vn-editor-shell">
      <EditorContent editor={editor} className="vn-editor" />
    </div>
  );
}

it("enter_khi_ghep_chu_khong_tach_khoi_du_react_doi_cho_khung_soan_thao", async () => {
  let editor: Editor | null = null;
  render(<Host onReady={(instance) => (editor = instance)} />);
  await waitFor(() => expect(editor).not.toBeNull());

  const view = editor!.view;
  expect(view.dom.parentElement?.className).toContain("vn-editor");
  editor!.commands.focus("end");

  const before = view.state.doc.childCount;
  view.dom.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true, data: "" }));
  const enter = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
  view.dom.dispatchEvent(enter);

  expect(view.state.doc.childCount).toBe(before);
  expect(enter.defaultPrevented).toBe(false);

  view.dom.dispatchEvent(
    new CompositionEvent("compositionend", { bubbles: true, data: "nhập" }),
  );
  editor!.destroy();
});
