/**
 * Bài kiểm cho capability `pages/block-input`.
 *
 * Tên mỗi bài kiểm chính là khóa tình huống mà `tools/scenario-coverage/check.py` sinh ra từ
 * `openspec/specs/pages/block-input/spec.md`, nên bộ soát phủ đếm được chúng. Đừng đổi tên.
 *
 * Khung soạn thảo dựng **qua React, qua `EditorSurface`** — đúng thứ ứng dụng dựng. Danh sách
 * lệnh, tay nắm kéo thả, con trỏ thả và việc đọc Markdown đều là của BlockNote; bài kiểm chạm
 * vào chúng qua đúng đường người dùng chạm, chứ không gọi hàm nội bộ.
 *
 * Phần bộ gõ tiếng Việt được diễn bằng **sự kiện ghép chữ thật** (`compositionstart`,
 * `compositionupdate`, `compositionend`) kèm việc bộ gõ sửa thẳng DOM — không phải bằng phím
 * thường. Bài kiểm chỉ bắn `keydown` sẽ xanh trong khi Telex thật đang vỡ.
 */
import { SideMenuExtension } from "@blocknote/core/extensions";
import { TextSelection } from "@tiptap/pm/state";
import { act } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import {
  blockTexts,
  blockTypes,
  composeSyllable,
  inlineText,
  menuShown,
  mountEditor,
  pressKey,
  settle,
  typePlain,
  type Harness,
} from "../test/editorHarness";
import { stubLayout, type LayoutStub } from "../test/layoutStub";
import { scrolledIntoView } from "../test/setup";

let harness: Harness | null = null;
let layout: LayoutStub | null = null;

async function mount(initial?: Parameters<typeof mountEditor>[0]): Promise<Harness> {
  harness = await mountEditor(initial);
  harness.editor.focus();
  return harness;
}

afterEach(() => {
  layout?.release();
  layout = null;
  harness?.destroy();
  harness = null;
});

/** Cấp của khối tiêu đề đầu tiên. `props` là hợp của mọi kiểu khối nên phải thu hẹp lại. */
function headingLevel(editor: Harness["editor"]): number | undefined {
  return (editor.document[0].props as { level?: number }).level;
}

/** Các mục đang hiện trong danh sách lệnh, theo nhãn. */
function menuItems(container: HTMLElement): string[] {
  return Array.from(container.querySelectorAll<HTMLElement>(".vn-slash-item")).map(
    (item) => item.querySelector(".vn-slash-title")?.textContent ?? "",
  );
}

/** Mục đang được chọn trong danh sách lệnh, theo nhãn. */
function selectedItem(container: HTMLElement): string | null {
  const selected = container.querySelector<HTMLElement>(
    '.vn-slash-item[aria-selected="true"]',
  );
  return selected?.querySelector(".vn-slash-title")?.textContent ?? null;
}



function paste(harnessed: Harness, text: string): void {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", { value: data });
  act(() => {
    harnessed.view.dom.dispatchEvent(event);
  });
}

describe("pages/block-input — lệnh gạch chéo", () => {
  it("pages_block_input__go_khong_dau_van_ra_lenh_co_dau", async () => {
    const { view, container } = await mount();
    typePlain(view, "/tieu");
    await settle();

    expect(menuShown(harness!)).toBe(true);
    // Gõ "tieu" không dấu vẫn ra lệnh viết có dấu.
    expect(menuItems(container)).toContain("Tiêu đề 1");
  });

  it("pages_block_input__chon_bang_ban_phim", async () => {
    const { view, container, editor } = await mount();
    typePlain(view, "/");
    await settle();
    expect(menuItems(container)[1]).toBe("Tiêu đề 1");

    pressKey(view, "ArrowDown");
    await settle();
    expect(selectedItem(container)).toBe("Tiêu đề 1");

    pressKey(view, "Enter");
    await settle();

    expect(blockTypes(editor)[0]).toBe("heading");
    expect(headingLevel(editor)).toBe(1);
    // Con trỏ phải nằm trong chính khối vừa đổi kiểu.
    expect(editor.getTextCursorPosition().block.id).toBe(editor.document[0].id);
    expect(menuShown(harness!)).toBe(false);
  });

  /**
   * Hồi quy: danh sách lệnh cao hơn khung (`max-height: 52vh; overflow: auto`), nên mục đang
   * chọn có thể nằm ngoài tầm nhìn. Trước khi sửa, bấm mũi tên có đổi `selectedIndex` nhưng
   * màn hình không nhúc nhích, người dùng tưởng phím mũi tên hỏng và phải lăn chuột.
   */
  it("mui ten keo muc dang chon vao tam nhin", async () => {
    const { view, container } = await mount();
    scrolledIntoView.length = 0;
    typePlain(view, "/");
    await settle();

    for (let step = 0; step < 6; step += 1) {
      pressKey(view, "ArrowDown");
      await settle();
    }

    const selected = container.querySelector<HTMLElement>('.vn-slash-item[aria-selected="true"]');
    expect(selected).not.toBeNull();
    expect(scrolledIntoView).toContain(selected);
  });

  it("pages_block_input__khong_co_lenh_nao_khop", async () => {
    const { view, container, editor } = await mount();
    typePlain(view, "/zxqw");
    await settle();

    // Không mục nào khớp: danh sách đóng, và trên màn hình không còn mục nào.
    expect(menuShown(harness!)).toBe(false);
    expect(menuItems(container)).toEqual([]);
    expect(container.querySelector(".vn-slash-menu")).toBeNull();
    // Chữ vừa gõ giữ nguyên như văn bản thường, khối không đổi kiểu.
    expect(blockTexts(editor)).toEqual(["/zxqw"]);
    expect(blockTypes(editor)).toEqual(["paragraph"]);
  });
});

describe("pages/block-input — bộ gõ tiếng Việt", () => {
  it("pages_block_input__go_tieng_viet_co_dau", async () => {
    const { view, editor } = await mount();

    composeSyllable(view, {
      keys: ["T", "i", "e", "e", "n", "g", "s"],
      previews: ["T", "Ti", "Tie", "Tiê", "Tiên", "Tiêng", "Tiếng"],
      result: "Tiếng",
    });
    expect(blockTexts(editor)).toEqual(["Tiếng"]);

    composeSyllable(view, {
      keys: ["V", "i", "e", "e", "t", "j"],
      previews: ["V", "Vi", "Vie", "Viê", "Việt", "Việt"],
      result: "Việt",
      prefix: "Tiếng ",
    });

    expect(blockTexts(editor)).toEqual(["Tiếng Việt"]);
    expect(blockTypes(editor)).toEqual(["paragraph"]);
  });

  it("pages_block_input__phim_enter_trong_luc_ghep_chu", async () => {
    const { view, editor } = await mount();

    // Bảng chọn chữ của bộ gõ đang mở: Enter là của bộ gõ, không được tạo khối mới.
    let enterDefaultPrevented = false;
    composeSyllable(view, {
      keys: ["n", "h", "a", "a", "p", "j"],
      previews: ["n", "nh", "nha", "nhâ", "nhâp", "nhập"],
      result: "nhập",
      whileComposing: () => {
        const event = pressKey(view, "Enter");
        enterDefaultPrevented = event.defaultPrevented;
      },
    });

    // Chỉ `stopImmediatePropagation`, không `preventDefault`: ngăn mặc định thì bộ gõ không
    // chốt được chữ.
    expect(enterDefaultPrevented).toBe(false);
    expect(blockTexts(editor)).toEqual(["nhập"]);
    expect(blockTypes(editor)).toEqual(["paragraph"]);

    // Cả khi danh sách lệnh đang mở, Enter trong lúc ghép chữ cũng không chạy lệnh nào.
    harness!.destroy();
    harness = null;
    const second = await mount();
    typePlain(second.view, "/tieu");
    await settle();
    expect(menuShown(second)).toBe(true);

    second.view.dom.dispatchEvent(
      new CompositionEvent("compositionstart", { bubbles: true, data: "" }),
    );
    pressKey(second.view, "Enter");
    await settle();

    expect(blockTypes(second.editor)).toEqual(["paragraph"]);
    expect(blockTexts(second.editor)).toEqual(["/tieu"]);
    expect(menuShown(second)).toBe(true);
  });
});

describe("pages/block-input — kéo thả khối", () => {
  const four = [
    { type: "paragraph" as const, content: "Khối một" },
    { type: "paragraph" as const, content: "Khối hai" },
    { type: "paragraph" as const, content: "Khối ba" },
    { type: "paragraph" as const, content: "Khối bốn" },
  ];

  function dragEvent(type: string, clientY: number, data: DataTransfer): DragEvent {
    const event = new Event(type, { bubbles: true, cancelable: true }) as DragEvent;
    Object.defineProperty(event, "dataTransfer", { value: data });
    Object.defineProperty(event, "clientY", { value: clientY });
    Object.defineProperty(event, "clientX", { value: 10 });
    return event;
  }

  function sideMenu(harnessed: Harness) {
    return harnessed.editor.getExtension(SideMenuExtension)!;
  }

  /**
   * Bắt đầu kéo khối ngoài cùng thứ `index`, **đúng chuỗi việc của ứng dụng thật**:
   *
   * 1. trình duyệt bắn `dragstart` trên tay nắm;
   * 2. `DragHandleButton` của BlockNote gọi `blockDragStart`, hàm này nhồi dữ liệu kéo vào
   *    `dataTransfer` (`blocknote/html`, `blocknote/parent`);
   * 3. chính sự kiện ấy nổi lên tới `document`, nơi BlockNote nghe `dragstart`, đọc
   *    `blocknote/html` vừa nhồi và dựng `view.dragging` với `move: true`.
   *
   * Tay nắm phải nằm **ngoài** `view.dom` — trong ứng dụng nó là một phần tử của menu lề, cạnh
   * khung soạn thảo chứ không nằm trong. Bắn `dragstart` từ trong `view.dom` thì bộ xử lý
   * `dragstart` của chính ProseMirror chạy trước, gọi `clearData()` và ghi dữ liệu kéo của nó
   * lên dữ liệu của BlockNote. Khi ấy khối vẫn chuyển đúng chỗ, nên bài kiểm vẫn xanh — mà
   * đường chạy đã là đường khác với ứng dụng. Đó là loại bài kiểm vô dụng mà phần này đã
   * trả giá một lần.
   *
   * Menu lề chỉ dựng tay nắm khi chuột đi qua khối, việc jsdom không làm được, nên ở đây dùng
   * một phần tử đứng thay, đặt đúng chỗ tay nắm thật đứng.
   */
  function startDrag(harnessed: Harness, index: number): DataTransfer {
    const data = new DataTransfer();
    const menu = sideMenu(harnessed);
    const handle = document.createElement("div");
    harnessed.container.appendChild(handle);
    const clientY = layout!.topHalf(index);
    act(() => {
      menu.blockDragStart({ dataTransfer: data, clientY }, harnessed.editor.document[index]);
      handle.dispatchEvent(dragEvent("dragstart", clientY, data));
    });
    handle.remove();

    // Thiếu bất cứ điều nào trong ba điều này là chưa kéo gì cả, và phần kiểm phía dưới vô
    // nghĩa: dữ liệu kéo phải là dữ liệu **của BlockNote**, và ProseMirror phải đang giữ một
    // phép kéo kiểu "chuyển" chứ không phải "chép".
    expect(data.getData("blocknote/html")).not.toBe("");
    expect(data.getData("blocknote/parent")).not.toBe("");
    expect(harnessed.view.dragging?.move).toBe(true);
    return data;
  }

  it("pages_block_input__keo_khoi_xuong_duoi", async () => {
    const current = await mount(four);
    layout = stubLayout(current.view);

    const data = startDrag(current, 0);

    // Thả vào nửa dưới của khối thứ ba: khối rơi vào giữa khối thứ ba và thứ tư.
    const target = current.view.dom.querySelectorAll(".bn-inline-content")[2] as HTMLElement;
    act(() => {
      target.dispatchEvent(dragEvent("dragover", layout!.bottomHalf(2), data));
      target.dispatchEvent(dragEvent("drop", layout!.bottomHalf(2), data));
      sideMenu(current).blockDragEnd();
    });
    await settle();

    expect(blockTexts(current.editor)).toEqual([
      "Khối hai",
      "Khối ba",
      "Khối một",
      "Khối bốn",
    ]);
  });

  it("pages_block_input__tha_ra_ngoai_vung_hop_le", async () => {
    const current = await mount(four);
    layout = stubLayout(current.view);
    const before = current.view.state.doc.toJSON();

    const data = startDrag(current, 0);

    // Thả ra ngoài hẳn vùng tài liệu, xa hơn lề thả 250px của BlockNote.
    const outside = document.createElement("div");
    document.body.appendChild(outside);
    act(() => {
      outside.dispatchEvent(dragEvent("dragover", layout!.farOutside(), data));
      outside.dispatchEvent(dragEvent("drop", layout!.farOutside(), data));
      sideMenu(current).blockDragEnd();
    });
    await settle();
    outside.remove();

    expect(current.view.state.doc.toJSON()).toEqual(before);
    expect(blockTexts(current.editor)).toEqual([
      "Khối một",
      "Khối hai",
      "Khối ba",
      "Khối bốn",
    ]);
  });
});

describe("pages/block-input — gõ tắt Markdown", () => {
  it("pages_block_input__go_ky_hieu_tieu_de", async () => {
    const { view, editor } = await mount();
    typePlain(view, "# Mở đầu");
    await settle();

    expect(blockTypes(editor)).toEqual(["heading"]);
    expect(headingLevel(editor)).toBe(1);
    // Ký hiệu `# ` không còn trong nội dung.
    expect(blockTexts(editor)).toEqual(["Mở đầu"]);
  });

  it("pages_block_input__ky_hieu_nam_giua_dong", async () => {
    const { view, editor } = await mount();
    typePlain(view, "Danh sách gồm - hai phần");
    await settle();

    expect(blockTypes(editor)).toEqual(["paragraph"]);
    expect(blockTexts(editor)).toEqual(["Danh sách gồm - hai phần"]);
  });
});

describe("pages/block-input — dán Markdown", () => {
  it("pages_block_input__dan_tai_lieu_markdown", async () => {
    const current = await mount();
    const document_ = [
      "# Báo cáo tuần",
      "",
      "- Việc đã xong",
      "- Việc còn lại",
      "",
      "| Tên | Số |",
      "| --- | --- |",
      "| Trang | 12 |",
    ].join("\n");

    paste(current, document_);
    await settle();

    // BlockNote coi mỗi mục danh sách là một khối ngoài cùng, nên danh sách hai mục ra hai khối.
    expect(blockTypes(current.editor)).toEqual([
      "heading",
      "bulletListItem",
      "bulletListItem",
      "table",
    ]);
    expect(blockTexts(current.editor).slice(0, 3)).toEqual([
      "Báo cáo tuần",
      "Việc đã xong",
      "Việc còn lại",
    ]);
    // Ô đầu của bảng phải là tiêu đề cột trong văn bản dán, không phải hàng gạch.
    const table = current.editor.document[3];
    if (table.type !== "table") throw new Error("Khối thứ tư phải là bảng");
    expect(inlineText(table.content.rows[0].cells[0])).toBe("Tên");
    expect(table.content.rows).toHaveLength(2);
  });

  it("pages_block_input__dan_mot_dong_chu_thuong", async () => {
    const current = await mount([{ type: "paragraph", content: "Mở đầu rồi kết thúc" }]);
    // Con trỏ vào giữa khối đang có chữ, ngay sau "Mở đầu r" (8 ký tự).
    current.editor.setTextCursorPosition(current.editor.document[0], "start");
    const middle = current.view.state.selection.from + 8;
    act(() => {
      current.view.dispatch(
        current.view.state.tr.setSelection(
          TextSelection.create(current.view.state.doc, middle),
        ),
      );
    });

    paste(current, "chen vao ");
    await settle();

    expect(blockTypes(current.editor)).toEqual(["paragraph"]);
    expect(blockTexts(current.editor)).toEqual(["Mở đầu rchen vao ồi kết thúc"]);
  });
});
