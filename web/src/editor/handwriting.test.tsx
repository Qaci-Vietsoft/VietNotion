import { act, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { mountEditor, settle, type Harness } from "../test/editorHarness";
import { HIGHLIGHTER_OPACITY, parseStrokes, type Stroke } from "./HandwritingBlock";

/**
 * Bài kiểm khung viết tay.
 *
 * Nét vẽ đi vào qua **Pointer Events thật** (`pointerdown`/`pointermove`/`pointerup`) với
 * `pointerType` đúng như thiết bị thật gửi, vì chính `pointerType` là thứ phân biệt "bút đang
 * viết" với "ngón tay đang cuộn trang".
 *
 * Chỗ jsdom không thay được trình duyệt: nó không cuộn gì cả. Nên bài kiểm cuối kiểm hai thứ
 * quyết định việc cuộn — khung không nuốt sự kiện (`defaultPrevented` vẫn sai) và `touch-action`
 * vẫn cho cuộn dọc. Việc trang cuộn thật thì phải vuốt thử trên máy có cảm ứng.
 */

/** jsdom chưa có `PointerEvent`, nên dựng một sự kiện mang đủ các trường cần dùng. */
function pointerEvent(type: string, init: {
  pointerType: string;
  clientX: number;
  clientY: number;
}): Event {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    clientX: init.clientX,
    clientY: init.clientY,
  });
  Object.defineProperty(event, "pointerType", { value: init.pointerType });
  Object.defineProperty(event, "pointerId", { value: 1 });
  return event;
}

function surfaceOf(harness: Harness): SVGSVGElement {
  const surface = harness.container.querySelector<SVGSVGElement>(".vn-ink-surface");
  if (!surface) throw new Error("Không thấy mặt vẽ");
  return surface;
}

/** Vẽ một nét: ấn xuống, kéo qua các điểm, nhấc lên. */
async function draw(
  harness: Harness,
  pointerType: string,
  points: [number, number][],
): Promise<void> {
  const surface = surfaceOf(harness);
  // Mỗi sự kiện một nhịp React: gộp cả nét vào một `act` thì `pointerup` chạy trước khi
  // React kịp ghi nhận nét đang vẽ, đúng như trong trình duyệt nó không bao giờ xảy ra.
  const fire = async (event: Event) => {
    await act(async () => {
      surface.dispatchEvent(event);
    });
  };
  await fire(
    pointerEvent("pointerdown", { pointerType, clientX: points[0][0], clientY: points[0][1] }),
  );
  for (const [x, y] of points.slice(1)) {
    await fire(pointerEvent("pointermove", { pointerType, clientX: x, clientY: y }));
  }
  const last = points[points.length - 1];
  await fire(
    pointerEvent("pointerup", { pointerType, clientX: last[0], clientY: last[1] }),
  );
}

function pressTool(harness: Harness, label: string): void {
  const button = harness.container.querySelector<HTMLButtonElement>(
    `.vn-ink-tool[aria-label="${label}"]`,
  );
  if (!button) throw new Error(`Không thấy nút ${label}`);
  act(() => button.click());
}

function strokesOf(harness: Harness): Stroke[] {
  const block = harness.editor.document.find((item) => item.type === "handwriting");
  return parseStrokes((block?.props as { strokes?: unknown } | undefined)?.strokes);
}

describe("pages/handwriting", () => {
  let harness: Harness | null = null;

  afterEach(() => {
    harness?.destroy();
    harness = null;
  });

  it("pages_handwriting__xoa_mot_net_da_ve", async () => {
    harness = await mountEditor([{ type: "handwriting" }]);
    await settle();

    // Ba nét bằng bút cảm ứng, nét giữa nằm tách hẳn khỏi hai nét kia.
    pressTool(harness, "Bút");
    await draw(harness, "pen", [[10, 10], [40, 10]]);
    await draw(harness, "pen", [[10, 100], [40, 100]]);
    await draw(harness, "pen", [[10, 200], [40, 200]]);
    await waitFor(() => expect(strokesOf(harness!)).toHaveLength(3));
    const before = strokesOf(harness);

    // Chọn công cụ tẩy và chạm vào nét giữa.
    pressTool(harness, "Tẩy");
    await draw(harness, "pen", [[25, 100]]);

    const after = strokesOf(harness);
    // Đúng nét đó bị xóa, các nét khác giữ nguyên từng điểm một.
    expect(after).toHaveLength(2);
    expect(after[0]).toEqual(before[0]);
    expect(after[1]).toEqual(before[2]);
  });

  it("pages_handwriting__to_da_quang_len_chu", async () => {
    harness = await mountEditor([{ type: "handwriting" }]);
    await settle();

    pressTool(harness, "Bút");
    await draw(harness, "pen", [[10, 50], [120, 50]]);
    pressTool(harness, "Bút dạ quang");
    await draw(harness, "pen", [[8, 50], [130, 52]]);
    await waitFor(() => expect(strokesOf(harness!)).toHaveLength(2));

    const surface = surfaceOf(harness);
    const behind = surface.querySelector(".vn-ink-behind");
    const above = surface.querySelector(".vn-ink-above");
    // Nét dạ quang nằm ở lớp dưới…
    expect(behind?.querySelectorAll("path")).toHaveLength(1);
    expect(behind?.querySelector("path")?.getAttribute("data-tool")).toBe("highlighter");
    // …và lớp đó được vẽ trước lớp nét bút, tức là nằm phía sau.
    expect(
      behind!.compareDocumentPosition(above!) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    // Lớp tô trong suốt một phần nên chữ bên dưới vẫn đọc được.
    expect(Number(behind?.getAttribute("opacity"))).toBe(HIGHLIGHTER_OPACITY);
    expect(HIGHLIGHTER_OPACITY).toBeLessThan(1);
    // Nét bút vẫn ở lớp trên, không bị lớp tô che.
    expect(above?.querySelectorAll("path")).toHaveLength(1);
    expect(above?.querySelector("path")?.getAttribute("data-tool")).toBe("pen");
  });

  it("pages_handwriting__vuot_ngon_tay_tren_khoi_viet_tay", async () => {
    harness = await mountEditor([{ type: "handwriting" }]);
    await settle();

    const surface = surfaceOf(harness);
    // Chưa bật công cụ vẽ nào: khung nhường thao tác cuộn dọc cho trình duyệt.
    expect(surface.style.touchAction).toBe("pan-y");

    const down = pointerEvent("pointerdown", { pointerType: "touch", clientX: 20, clientY: 20 });
    await act(async () => {
      surface.dispatchEvent(down);
    });
    await act(async () => {
      surface.dispatchEvent(
        pointerEvent("pointermove", { pointerType: "touch", clientX: 20, clientY: 90 }),
      );
    });
    await act(async () => {
      surface.dispatchEvent(
        pointerEvent("pointerup", { pointerType: "touch", clientX: 20, clientY: 90 }),
      );
    });

    // Không nét nào được thêm…
    expect(strokesOf(harness)).toHaveLength(0);
    expect(surface.querySelectorAll("path")).toHaveLength(0);
    // …và khung không chặn sự kiện, nên trang cuộn như thường.
    expect(down.defaultPrevented).toBe(false);

    // Bút cảm ứng thì viết được ngay, không phải bật gì.
    await draw(harness, "pen", [[10, 10], [30, 30]]);
    await waitFor(() => expect(strokesOf(harness!)).toHaveLength(1));
  });

  it("net_duoc_luu_theo_diem_mau_va_do_day_chu_khong_phai_anh", async () => {
    harness = await mountEditor([{ type: "handwriting" }]);
    await settle();

    pressTool(harness, "Bút");
    await draw(harness, "pen", [[10, 10], [20, 24], [31, 30]]);
    await waitFor(() => expect(strokesOf(harness!)).toHaveLength(1));

    const [stroke] = strokesOf(harness);
    expect(stroke.tool).toBe("pen");
    expect(stroke.color).toMatch(/^#[0-9a-f]{6}$/i);
    expect(stroke.width).toBeGreaterThan(0);
    expect(stroke.points).toEqual([
      [10, 10],
      [20, 24],
      [31, 30],
    ]);
    // Dữ liệu khối là nét, không phải ảnh đã dựng.
    const raw = JSON.stringify(harness.editor.document[0]?.props);
    expect(raw).not.toContain("data:");
    expect(raw).not.toContain("base64");
  });
});
