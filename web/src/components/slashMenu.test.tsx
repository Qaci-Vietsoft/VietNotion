import { render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SlashCommand } from "../editor/slashCommands";
import { SlashMenu } from "./SlashMenu";

/**
 * Lỗi đã gặp trong demo: bấm ↓ quá mục thứ sáu thì vệt chọn chạy ra ngoài đáy danh sách,
 * danh sách đứng yên. Nguyên nhân là menu tự vẽ không cuộn mục đang chọn vào khung nhìn như
 * bản sẵn có của BlockNote vẫn làm.
 *
 * jsdom không dựng bố cục nên không đo được "mục có nằm trong khung không". Thay vào đó bài
 * kiểm bắt đúng hành vi gây ra điều đó: mỗi lần mục được chọn đổi, mục ấy phải được yêu cầu
 * cuộn vào khung nhìn. Việc cuộn thật đã được xem trong trình duyệt của Orca.
 */

function command(id: string, group: string): SlashCommand {
  return { id, title: id, group, onItemClick: () => {} } as SlashCommand;
}

const ITEMS: SlashCommand[] = [
  command("van-ban", "Văn bản"),
  command("tieu-de-1", "Văn bản"),
  command("gach-dau-dong", "Danh sách"),
  command("viec-can-lam", "Danh sách"),
  command("so-do", "Chèn"),
];

describe("Danh sách lệnh gạch chéo", () => {
  const scrolled: Array<{ id: string; options: unknown }> = [];
  const original = Element.prototype.scrollIntoView;

  beforeEach(() => {
    scrolled.length = 0;
    Element.prototype.scrollIntoView = vi.fn(function (this: Element, options?: unknown) {
      scrolled.push({ id: this.id || this.className.toString(), options });
    });
  });

  afterEach(() => {
    Element.prototype.scrollIntoView = original;
  });

  it("bam_mui_ten_thi_muc_dang_chon_duoc_cuon_vao_khung", () => {
    const view = render(<SlashMenu items={ITEMS} selectedIndex={0} onItemClick={() => {}} loadingState="loaded" />);
    scrolled.length = 0;

    view.rerender(<SlashMenu items={ITEMS} selectedIndex={4} onItemClick={() => {}} loadingState="loaded" />);

    expect(scrolled.map((call) => call.id)).toContain("bn-suggestion-menu-item-4");
    // `nearest`: chỉ cuộn khi mục đã khuất, không giật danh sách khi mục vẫn đang thấy.
    expect(scrolled[0].options).toEqual({ block: "nearest" });
  });

  it("muc_dau_nhom_keo_ca_ten_nhom_vao_khung", () => {
    const view = render(<SlashMenu items={ITEMS} selectedIndex={4} onItemClick={() => {}} loadingState="loaded" />);
    scrolled.length = 0;

    // Mục 2 là mục đầu của nhóm "Danh sách".
    view.rerender(<SlashMenu items={ITEMS} selectedIndex={2} onItemClick={() => {}} loadingState="loaded" />);

    expect(scrolled.map((call) => call.id)).toEqual([
      "bn-suggestion-menu-item-2",
      "vn-slash-group-label",
    ]);
  });

  it("khong_khop_lenh_nao_thi_dong_han", () => {
    const view = render(<SlashMenu items={[]} selectedIndex={0} onItemClick={() => {}} loadingState="loaded" />);
    expect(view.container.querySelector(".vn-slash-menu")).toBeNull();
  });
});
