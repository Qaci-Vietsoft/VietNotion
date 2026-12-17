import { afterEach, expect, it, vi } from "vitest";

import { mountEditor, settle, type Harness } from "../test/editorHarness";
import { filterCommands, guestSlashCommands } from "./slashCommands";

let harness: Harness | null = null;
afterEach(() => {
  harness?.destroy();
  harness = null;
});

it("viet_thu_khong_co_lenh_can_may_chu_ma_co_muc_anh_bi_khoa", async () => {
  harness = await mountEditor([{ type: "paragraph", content: "" }]);
  await settle();
  const onLocked = vi.fn();
  const commands = guestSlashCommands(harness.editor, onLocked);
  const ids = commands.map((command) => command.id);
  expect(ids).not.toContain("image");
  expect(ids).not.toContain("diagram-plantuml");
  for (const kept of ["heading-1", "task-list", "table", "code-block", "math-block", "diagram-mermaid", "canvas"]) expect(ids).toContain(kept);
  const [image] = filterCommands("anh", commands).filter((command) => command.id === "image-locked");
  image.onItemClick();
  expect(onLocked).toHaveBeenCalledWith("Chèn ảnh");
});
