import { fireEvent, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { blockElements, mountEditor, settle, type Harness } from "../test/editorHarness";

/**
 * Khối công thức. Lớp gọi KaTeX (`./mathRenderer`) được thay bằng bản giả để bài kiểm xem
 * đúng hành vi của khối: dựng hình, báo lỗi tại chỗ, không làm vỡ khối khác. Việc KaTeX thật
 * dựng và báo lỗi đúng được kiểm riêng ở `mathRenderer.test.ts`.
 */
vi.mock("./mathRenderer", () => ({
  renderMath: vi.fn(async (latex: string) => {
    if (latex.includes("\\sai")) throw new Error("KaTeX parse error: Undefined control sequence: \\sai");
    return `<span class="katex">${latex}</span>`;
  }),
}));

describe("editor/math-block", () => {
  let harness: Harness | null = null;
  afterEach(() => {
    harness?.destroy();
    harness = null;
  });

  it("math_block__hien_cong_thuc_da_dung_va_giu_nguyen_van", async () => {
    harness = await mountEditor([{ type: "math", content: "E = mc^2" }]);
    await settle();
    await waitFor(() =>
      expect(harness!.container.querySelector(".vn-math-rendered .katex")?.textContent).toBe(
        "E = mc^2",
      ),
    );
    // Nguyên văn LaTeX vẫn là nội dung khối, chỉ bị ẩn khi không sửa.
    expect(harness.container.querySelector(".vn-math-body")?.textContent).toBe("E = mc^2");
    expect(harness.container.querySelector(".vn-math-body")?.hasAttribute("hidden")).toBe(true);
  });

  it("math_block__latex_sai_bao_loi_tai_khoi_va_khong_vo_trang", async () => {
    harness = await mountEditor([
      { type: "paragraph", content: "Trước" },
      { type: "math", content: "\\sai{x}" },
      { type: "math", content: "x^2" },
      { type: "paragraph", content: "Sau" },
    ]);
    await settle();
    const [broken, healthy] = Array.from(harness.container.querySelectorAll(".vn-math"));
    await waitFor(() =>
      expect(broken.querySelector(".vn-math-error")?.textContent).toContain("Undefined control"),
    );
    // Khối sai mở sẵn ô nguyên văn để sửa, không nuốt chữ người dùng gõ.
    expect(broken.querySelector(".vn-math-body")?.hasAttribute("hidden")).toBe(false);
    expect(broken.querySelector(".vn-math-body")?.textContent).toBe("\\sai{x}");
    await waitFor(() => expect(healthy.querySelector(".vn-math-rendered")).not.toBeNull());
    expect(healthy.querySelector(".vn-math-error")).toBeNull();
    expect(blockElements(harness.view)).toHaveLength(4);
  });

  it("math_block__bam_vao_cong_thuc_thi_mo_o_latex_de_sua", async () => {
    harness = await mountEditor([{ type: "math", content: "x^2" }]);
    await settle();
    const block = harness.container.querySelector(".vn-math") as HTMLElement;
    await waitFor(() => expect(block.querySelector(".vn-math-rendered")).not.toBeNull());
    expect(block.dataset.editing).toBe("false");
    fireEvent.click(block.querySelector(".vn-math-rendered") as HTMLElement);
    await waitFor(() => expect(block.dataset.editing).toBe("true"));
    expect(block.querySelector(".vn-math-body")?.hasAttribute("hidden")).toBe(false);
  });
});
