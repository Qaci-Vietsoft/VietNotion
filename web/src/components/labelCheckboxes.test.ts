import { describe, expect, it } from "vitest";

import { labelCheckboxes } from "./EditorSurface";

describe("labelCheckboxes", () => {
  it("đặt tên ô tích theo chữ của dòng việc cần làm", () => {
    const root = document.createElement("div");
    root.innerHTML = `
      <div class="bn-block-content" data-content-type="checkListItem"><div><input type="checkbox"></div><p>Mua sữa</p></div>
      <div class="bn-block-content" data-content-type="checkListItem"><div><input type="checkbox"></div><p></p></div>
      <div class="bn-block-content" data-content-type="paragraph"><input type="checkbox"></div>`;
    labelCheckboxes(root);
    const boxes = root.querySelectorAll("input");
    expect(boxes[0].getAttribute("aria-label")).toBe("Đánh dấu xong: Mua sữa");
    expect(boxes[1].getAttribute("aria-label")).toBe("Đánh dấu xong");
    expect(boxes[2].hasAttribute("aria-label")).toBe(false);
  });
});
