import { describe, expect, it } from "vitest";

import { renderMath } from "./mathRenderer";

describe("editor/math-renderer (KaTeX thật)", () => {
  it("dung_cong_thuc_hop_le_thanh_html_katex", async () => {
    const html = await renderMath("\\frac{a}{b} + \\sqrt{x}");
    expect(html).toContain("katex-display");
    expect(html).toContain("<math");
  });

  it("latex_sai_nem_loi_de_khoi_bao_tai_cho", async () => {
    await expect(renderMath("\\khongtontai{x}")).rejects.toThrow(/Undefined control sequence/);
    await expect(renderMath("\\frac{1}{")).rejects.toThrow();
  });
});
