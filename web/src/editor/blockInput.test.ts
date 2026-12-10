/**
 * Bài kiểm cho capability `pages/block-input`.
 *
 * Tên mỗi bài kiểm chính là khóa tình huống mà `tools/scenario-coverage/check.py` sinh ra từ
 * `openspec/specs/pages/block-input/spec.md`, nên bộ soát phủ đếm được chúng.
 *
 * Phần bộ gõ tiếng Việt được diễn bằng **sự kiện ghép chữ thật** (`compositionstart`,
 * `compositionupdate`, `compositionend`) kèm việc bộ gõ sửa thẳng DOM — không phải bằng phím
 * thường. Bài kiểm chỉ bắn `keydown` sẽ xanh trong khi Telex thật đang vỡ.
 */
import { afterEach, describe, expect, it } from "vitest";

import { BLOCK_MIME } from "./blockDrag";
import {
  blockTexts,
  blockTypes,
  composeSyllable,
  mountEditor,
  pressKey,
  typePlain,
  type Harness,
} from "../test/editorHarness";

let harness: Harness | null = null;

function mount(content?: string): Harness {
  harness = mountEditor(content);
  harness.editor.commands.focus("start");
  return harness;
}

afterEach(() => {
  harness?.destroy();
  harness = null;
});

/** Chờ hết vòng vi tác vụ: danh sách lệnh lấy mục qua `await`, nên trạng thái tới sau một nhịp. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

function paste(harnessed: Harness, text: string): void {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", { value: data });
  harnessed.view.dom.dispatchEvent(event);
}

describe("pages/block-input — lệnh gạch chéo", () => {
  it("pages_block_input__go_khong_dau_van_ra_lenh_co_dau", async () => {
    const { view, controller } = mount();
    typePlain(view, "/tieu");
    await settle();

    const state = controller.getState();
    expect(state.open).toBe(true);
    expect(state.items.map((item) => item.label)).toContain("Tiêu đề 1");
  });

  it("pages_block_input__chon_bang_ban_phim", async () => {
    const { view, controller } = mount();
    typePlain(view, "/");
    await settle();
    expect(controller.getState().items[1].label).toBe("Tiêu đề 1");

    pressKey(view, "ArrowDown");
    expect(controller.getState().selected).toBe(1);
    pressKey(view, "Enter");
    await settle();

    expect(blockTypes(view)[0]).toBe("heading");
    expect(view.state.doc.firstChild?.attrs.level).toBe(1);
    // Con trỏ phải nằm trong chính khối vừa đổi kiểu.
    const { $from } = view.state.selection;
    expect($from.parent.type.name).toBe("heading");
    expect(controller.getState().open).toBe(false);
  });

  it("pages_block_input__khong_co_lenh_nao_khop", async () => {
    const { view, controller } = mount();
    typePlain(view, "/zxqw");
    await settle();

    expect(controller.getState().open).toBe(false);
    // Chữ vừa gõ giữ nguyên như văn bản thường, khối không đổi kiểu.
    expect(blockTexts(view)).toEqual(["/zxqw"]);
    expect(blockTypes(view)).toEqual(["paragraph"]);
  });
});

describe("pages/block-input — bộ gõ tiếng Việt", () => {
  it("pages_block_input__go_tieng_viet_co_dau", () => {
    const { view } = mount();

    composeSyllable(view, {
      keys: ["T", "i", "e", "e", "n", "g", "s"],
      previews: ["T", "Ti", "Tie", "Tiê", "Tiên", "Tiêng", "Tiếng"],
      result: "Tiếng",
    });
    expect(blockTexts(view)).toEqual(["Tiếng"]);

    composeSyllable(view, {
      keys: ["V", "i", "e", "e", "t", "j"],
      previews: ["V", "Vi", "Vie", "Viê", "Việt", "Việt"],
      result: "Việt",
      prefix: "Tiếng ",
    });

    expect(blockTexts(view)).toEqual(["Tiếng Việt"]);
    expect(blockTypes(view)).toEqual(["paragraph"]);
  });

  it("pages_block_input__phim_enter_trong_luc_ghep_chu", async () => {
    const { view, controller } = mount();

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

    expect(enterDefaultPrevented).toBe(false);
    expect(blockTexts(view)).toEqual(["nhập"]);
    expect(blockTypes(view)).toEqual(["paragraph"]);

    // Cả khi danh sách lệnh đang mở, Enter trong lúc ghép chữ cũng không chạy lệnh nào.
    harness!.destroy();
    harness = null;
    const second = mount();
    typePlain(second.view, "/tieu");
    await settle();
    expect(second.controller.getState().open).toBe(true);

    second.view.dom.dispatchEvent(
      new CompositionEvent("compositionstart", { bubbles: true, data: "" }),
    );
    pressKey(second.view, "Enter");
    await settle();

    expect(blockTypes(second.view)).toEqual(["paragraph"]);
    expect(blockTexts(second.view)).toEqual(["/tieu"]);
    expect(second.controller.getState().open).toBe(true);
    void controller;
  });
});

describe("pages/block-input — kéo thả khối", () => {
  function stubLayout(view: Harness["view"]): void {
    Array.from(view.dom.children).forEach((child, index) => {
      const top = index * 100;
      Object.defineProperty(child, "getBoundingClientRect", {
        configurable: true,
        value: () => ({
          top,
          bottom: top + 100,
          height: 100,
          left: 0,
          right: 200,
          width: 200,
          x: 0,
          y: top,
          toJSON: () => ({}),
        }),
      });
    });
  }

  function dragEvent(type: string, clientY: number, data: DataTransfer): DragEvent {
    const event = new Event(type, { bubbles: true, cancelable: true }) as DragEvent;
    Object.defineProperty(event, "dataTransfer", { value: data });
    Object.defineProperty(event, "clientY", { value: clientY });
    Object.defineProperty(event, "clientX", { value: 10 });
    return event;
  }

  const four = "<p>Khối một</p><p>Khối hai</p><p>Khối ba</p><p>Khối bốn</p>";

  it("pages_block_input__keo_khoi_xuong_duoi", () => {
    const { view, wrapper } = mount(four);
    stubLayout(view);
    const handle = wrapper.querySelector<HTMLElement>('[data-testid="vn-drag-handle"]');
    expect(handle).not.toBeNull();

    const first = view.dom.children[0] as HTMLElement;
    first.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
    expect(handle!.dataset.blockPos).toBe("0");

    const data = new DataTransfer();
    handle!.dispatchEvent(dragEvent("dragstart", 10, data));
    expect(data.getData(BLOCK_MIME)).toBe("0");

    // Thả vào nửa dưới của khối thứ ba: khối rơi vào giữa khối thứ ba và thứ tư.
    const third = view.dom.children[2] as HTMLElement;
    third.dispatchEvent(dragEvent("dragover", 280, data));
    third.dispatchEvent(dragEvent("drop", 280, data));
    handle!.dispatchEvent(dragEvent("dragend", 280, data));

    expect(blockTexts(view)).toEqual(["Khối hai", "Khối ba", "Khối một", "Khối bốn"]);
  });

  it("pages_block_input__tha_ra_ngoai_vung_hop_le", () => {
    const { view, wrapper } = mount(four);
    stubLayout(view);
    const before = view.state.doc.toJSON();
    const handle = wrapper.querySelector<HTMLElement>('[data-testid="vn-drag-handle"]')!;

    const first = view.dom.children[0] as HTMLElement;
    first.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));

    const data = new DataTransfer();
    handle.dispatchEvent(dragEvent("dragstart", 10, data));

    // Thả ra ngoài hẳn vùng tài liệu.
    const outside = document.createElement("div");
    document.body.appendChild(outside);
    outside.dispatchEvent(dragEvent("dragover", 900, data));
    outside.dispatchEvent(dragEvent("drop", 900, data));
    handle.dispatchEvent(dragEvent("dragend", 900, data));
    outside.remove();

    expect(view.state.doc.toJSON()).toEqual(before);
    expect(blockTexts(view)).toEqual(["Khối một", "Khối hai", "Khối ba", "Khối bốn"]);
  });
});

describe("pages/block-input — gõ tắt Markdown", () => {
  it("pages_block_input__go_ky_hieu_tieu_de", () => {
    const { view } = mount();
    typePlain(view, "# Mở đầu");

    expect(blockTypes(view)).toEqual(["heading"]);
    expect(view.state.doc.firstChild?.attrs.level).toBe(1);
    // Ký hiệu `# ` không còn trong nội dung.
    expect(blockTexts(view)).toEqual(["Mở đầu"]);
  });

  it("pages_block_input__ky_hieu_nam_giua_dong", () => {
    const { view } = mount();
    typePlain(view, "Danh sách gồm - hai phần");

    expect(blockTypes(view)).toEqual(["paragraph"]);
    expect(blockTexts(view)).toEqual(["Danh sách gồm - hai phần"]);
  });
});

describe("pages/block-input — dán Markdown", () => {
  it("pages_block_input__dan_tai_lieu_markdown", () => {
    const current = mount();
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

    expect(blockTypes(current.view)).toEqual(["heading", "bulletList", "table"]);
    expect(current.view.state.doc.firstChild?.textContent).toBe("Báo cáo tuần");
    const list = current.view.state.doc.child(1);
    expect([list.child(0).textContent, list.child(1).textContent]).toEqual([
      "Việc đã xong",
      "Việc còn lại",
    ]);
    expect(current.view.state.doc.child(2).child(0).child(0).textContent).toBe("Tên");
  });

  it("pages_block_input__dan_mot_dong_chu_thuong", () => {
    const current = mount("<p>Mở đầu rồi kết thúc</p>");
    current.editor.commands.setTextSelection(9);

    paste(current, "chen vao ");

    expect(blockTypes(current.view)).toEqual(["paragraph"]);
    expect(blockTexts(current.view)).toEqual(["Mở đầu rchen vao ồi kết thúc"]);
  });
});
