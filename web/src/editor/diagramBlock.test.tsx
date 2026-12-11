import { waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { blockElements, mountEditor, settle, type Harness } from "../test/editorHarness";
import { filterCommands, slashCommands } from "./slashCommands";
import { setDiagramEngines } from "./diagramRuntime";

/**
 * Bài kiểm cho khối sơ đồ.
 *
 * **Lớp gọi Mermaid bị thay bằng bản giả** (`./mermaidRenderer`, không phải gói `mermaid`).
 * Mermaid thật đo kích thước chữ để xếp hình, mà jsdom không đo được; chạy thật ở đây chỉ
 * kiểm được jsdom chứ không kiểm được điều đặc tả hỏi. Điều đặc tả hỏi là: **một khối sơ đồ
 * hỏng thì chỉ mình nó hỏng**. Bản giả bắt đúng chuyện đó — sơ đồ nào hỏng thì ném lỗi như
 * Mermaid thật ném, và bài kiểm xem khối bên cạnh có còn nguyên không.
 *
 * Việc Mermaid thật vẽ đúng hình đã được xem bằng mắt trong trình duyệt của Orca: một sơ đồ
 * `graph TD` bốn nút dựng ra đủ bốn nút trên trang thật.
 */

const rendered: string[] = [];

vi.mock("./mermaidRenderer", () => ({
  renderMermaid: vi.fn(async (id: string, source: string) => {
    // Mermaid thật ném lỗi khi gặp cú pháp nó không hiểu; bản giả ném đúng chỗ đó.
    if (source.includes("KHÔNG_HỢP_LỆ")) {
      throw new Error("Parse error on line 2");
    }
    rendered.push(source);
    const nodes = source
      .split("\n")
      .slice(1)
      .flatMap((line) => line.split(/-+>|--/))
      .map((part) => part.trim().replace(/\[.*/, ""))
      .filter((name) => /^[A-Za-z0-9_]+$/.test(name));
    const unique = Array.from(new Set(nodes));
    return `<svg id="${id}">${unique
      .map((name) => `<g class="node" data-id="${name}"></g>`)
      .join("")}</svg>`;
  }),
}));

describe("pages/diagram-blocks", () => {
  let harness: Harness | null = null;

  beforeEach(() => {
    rendered.length = 0;
    setDiagramEngines(["mermaid", "plantuml"]);
  });

  afterEach(() => {
    harness?.destroy();
    harness = null;
  });

  it("pages_diagram_blocks__cu_phap_sai_chi_hong_mot_khoi", async () => {
    harness = await mountEditor([
      { type: "paragraph", content: "Đoạn trước" },
      {
        type: "diagram",
        props: { engine: "mermaid" },
        content: "graph TD\n  KHÔNG_HỢP_LỆ -->",
      },
      {
        type: "diagram",
        props: { engine: "mermaid" },
        content: "graph TD\n  A[Bắt đầu] --> B[Xong]",
      },
      { type: "paragraph", content: "Đoạn sau" },
    ]);
    await settle();

    const broken = harness.container.querySelectorAll(".vn-diagram")[0];
    const healthy = harness.container.querySelectorAll(".vn-diagram")[1];

    // Khối hỏng báo lỗi ngay tại khối…
    await waitFor(() => {
      expect(broken.querySelector(".vn-diagram-error")?.textContent).toContain("Parse error");
    });
    // …và vẫn hiện nguyên văn chữ, không nuốt mất nội dung người dùng gõ.
    expect(broken.querySelector(".vn-diagram-text")?.textContent).toContain("KHÔNG_HỢP_LỆ");
    expect(broken.querySelector(".vn-diagram-canvas")?.innerHTML).toBe("");

    // Các khối khác vẫn hiện bình thường: khối sơ đồ bên cạnh vẫn dựng được…
    await waitFor(() => {
      expect(healthy.querySelector(".vn-diagram-canvas")?.innerHTML).toContain("<svg");
    });
    expect(healthy.querySelector(".vn-diagram-error")).toBeNull();
    // …và cả bốn khối của trang còn nguyên, đúng thứ tự.
    expect(blockElements(harness.view)).toHaveLength(4);
    expect(harness.editor.document.map((block) => block.type)).toEqual([
      "paragraph",
      "diagram",
      "diagram",
      "paragraph",
    ]);
  });

  it("so_do_mermaid_duoc_dung_ngay_tren_may_nguoi_dung", async () => {
    const source = "graph TD\n  A[Nhận đề] --> B[Giải]\n  B --> C[Nộp]\n  B --> D[Hỏi lại]";
    harness = await mountEditor([
      { type: "diagram", props: { engine: "mermaid" }, content: source },
    ]);
    await settle();

    const canvas = harness.container.querySelector(".vn-diagram-canvas");
    await waitFor(() => expect(canvas?.innerHTML).toContain("<svg"));
    expect(canvas?.querySelectorAll("g.node")).toHaveLength(4);
    // Nội dung sơ đồ đi thẳng vào thư viện chạy trên máy, không qua máy chủ nào.
    expect(rendered).toEqual([source]);
    // Nguyên văn chữ vẫn là nội dung khối.
    expect(harness.editor.document[0]?.type).toBe("diagram");
    expect(harness.container.querySelector(".vn-diagram-text")?.textContent).toContain(
      "Nhận đề",
    );
  });

  it("lenh_chen_plantuml_bien_mat_khi_quan_tri_vien_tat", async () => {
    harness = await mountEditor([{ type: "paragraph", content: "" }]);
    await settle();

    const names = () => slashCommands(harness!.editor).map((command) => command.id);
    expect(names()).toContain("diagram-plantuml");
    expect(filterCommands("plantuml", slashCommands(harness!.editor))).toHaveLength(1);

    // Máy chủ nói không gian này đã tắt PlantUML.
    setDiagramEngines(["mermaid"]);

    expect(names()).not.toContain("diagram-plantuml");
    expect(names()).toContain("diagram-mermaid");
    expect(filterCommands("plantuml", slashCommands(harness!.editor))).toHaveLength(0);
    // Gõ không dấu vẫn ra lệnh Mermaid.
    expect(filterCommands("so do", slashCommands(harness!.editor)).map((c) => c.id)).toContain(
      "diagram-mermaid",
    );
  });
});
