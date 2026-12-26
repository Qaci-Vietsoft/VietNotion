/**
 * VN_02: gõ phím tắt Markdown bằng Simple Telex thì ký tự cú pháp bị lặp (`` `code `` nhân đôi).
 *
 * Tiptap áp quy tắc Markdown ngay ở `compositionend`, lúc trình duyệt thật có thể chưa cho
 * ProseMirror đọc xong chữ bộ gõ vừa chốt. Lá chắn bộ gõ hoãn quy tắc tới khi bộ gõ xong hẳn rồi
 * mới áp, đúng một lần.
 *
 * jsdom không có bộ gõ thật nên không dựng lại được cảnh chữ bị chèn hai lần; bài kiểm này giữ hai
 * điều mà cách sửa dựa vào: quy tắc **không** chạy trong lúc vừa ghép chữ xong, và **vẫn** chạy sau
 * đó (phím tắt không mất tác dụng với người gõ Telex), không thừa ký tự nào.
 */
import { expect, it } from "vitest";

import { INPUT_RULE_RETRY_MS } from "./ime";
import { composeSyllable, mountEditor, settle, typePlain } from "../test/editorHarness";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

it("phim_tat_markdown_sau_khi_ghep_chu_duoc_hoan_roi_ap_dung_mot_lan", async () => {
  const harness = await mountEditor([{ type: "paragraph", content: "`cod" }]);
  const { view, editor } = harness;
  editor.setTextCursorPosition(editor.document[0], "end");

  composeSyllable(view, { keys: ["e", "`"], previews: ["e", "e`"], result: "e`", prefix: "`cod" });
  await settle();
  // Vừa chốt chữ: chưa đụng tới, để ProseMirror đọc xong chữ của bộ gõ đã.
  expect(editor.document[0].content).toEqual([{ type: "text", text: "`code`", styles: {} }]);

  await wait(INPUT_RULE_RETRY_MS + 40);
  expect(editor.document[0].content).toEqual([{ type: "text", text: "code", styles: { code: true } }]);
  harness.destroy();
});

it("go_thuong_khong_qua_bo_go_van_ap_phim_tat_ngay", async () => {
  const harness = await mountEditor([{ type: "paragraph", content: "" }]);
  const { view, editor } = harness;
  editor.setTextCursorPosition(editor.document[0], "end");
  typePlain(view, "a **đậm**");
  expect(editor.document[0].content).toEqual([
    { type: "text", text: "a ", styles: {} },
    { type: "text", text: "đậm", styles: { bold: true } },
  ]);
  harness.destroy();
});
