/**
 * Hồi quy cho một lỗi thật: lá chắn bộ gõ từng gắn bộ bắt phím lên **phần tử cha** của
 * `view.dom`. Trong bài kiểm dựng tay thì đúng, nhưng lớp React bọc ngoài dời `view.dom` sang
 * nơi khác sau khi plugin đã dựng, nên ở ứng dụng thật phần tử cha ấy không còn là tổ tiên của
 * khung soạn thảo và Enter trong lúc ghép chữ lại tách khối.
 *
 * Đổi sang BlockNote không làm lỗi ấy biến mất: `BlockNoteView` cũng dựng `view.dom` vào cây
 * React của nó.
 *
 * Hai điều làm nên giá trị của bài kiểm này — thiếu điều nào thì nó xanh mà chẳng chứng minh gì:
 *
 * 1. **Dời `view.dom` sang phần tử khác sau khi trình soạn thảo đã dựng.** Đó chính là việc lớp
 *    bọc React làm, và là lúc duy nhất cách gắn sai lộ ra. Không dời thì gắn lên phần tử cha
 *    cũng chặn được Enter, nên bài kiểm không phân biệt được đúng với sai. Đã thử: bỏ bước dời
 *    thì bản gắn-lên-phần-tử-cha vẫn xanh.
 * 2. **Diễn lượt ghép chữ Telex thật** — sự kiện ghép chữ kèm việc bộ gõ sửa thẳng text node —
 *    chứ không chỉ bắn `keydown`. Bài kiểm chỉ bắn `keydown` sẽ xanh trong khi Telex thật vỡ.
 *
 * Đã kiểm lại bằng cách phá mã: tháo hẳn lá chắn, và gắn lá chắn lên `view.dom.parentElement`
 * như lỗi cũ — cả hai đều làm bài kiểm này đỏ, với đúng triệu chứng thật là khối bị tách làm hai.
 */
import { expect, it } from "vitest";

import { blockTexts, blockTypes, composeSyllable, mountEditor } from "../test/editorHarness";

it("enter_khi_ghep_chu_khong_tach_khoi_du_react_doi_cho_khung_soan_thao", async () => {
  const harness = await mountEditor([{ type: "paragraph", content: "nh" }]);
  const { view, editor } = harness;

  // Chính là cái bẫy: `view.dom` nằm trong cây của BlockNote, không nằm dưới phần tử mà plugin
  // thấy lúc dựng.
  const parentAtMount = view.dom.parentElement!;
  expect(parentAtMount.className).toContain("bn-container");

  // Dời khung soạn thảo sang phần tử khác, đúng việc lớp bọc React làm sau khi plugin đã dựng.
  // Từ đây, phần tử cha lúc dựng không còn là tổ tiên của khung soạn thảo nữa.
  const moved = document.createElement("div");
  harness.container.appendChild(moved);
  moved.appendChild(view.dom);
  expect(parentAtMount.contains(view.dom)).toBe(false);

  editor.focus();
  const before = editor.document.length;

  // Bảng chọn chữ của bộ gõ đang mở: Enter là của bộ gõ, không được tách khối.
  let enterDefaultPrevented = false;
  composeSyllable(view, {
    keys: ["a", "a", "p", "j"],
    previews: ["nha", "nhâ", "nhâp", "nhập"],
    result: "nhập",
    whileComposing: () => {
      const enter = new KeyboardEvent("keydown", {
        key: "Enter",
        bubbles: true,
        cancelable: true,
      });
      view.dom.dispatchEvent(enter);
      enterDefaultPrevented = enter.defaultPrevented;
    },
  });

  expect(editor.document.length).toBe(before);
  // Chỉ `stopImmediatePropagation`; `preventDefault` sẽ làm bộ gõ không chốt được chữ.
  expect(enterDefaultPrevented).toBe(false);
  expect(blockTexts(editor)).toEqual(["nhập"]);
  expect(blockTypes(editor)).toEqual(["paragraph"]);

  harness.destroy();
});
