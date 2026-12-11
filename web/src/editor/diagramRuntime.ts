import { api } from "../api";

/**
 * Chỗ đứng chung cho khối sơ đồ.
 *
 * Một đặc tả khối của BlockNote chỉ nhận được `block` và `editor`, không nhận được props của
 * React, nên khối sơ đồ không tự biết nó đang nằm ở trang nào hay không gian nào đã tắt
 * PlantUML. [`PageEditor`](../components/PageEditor.tsx) ghi hai thứ đó vào đây mỗi khi đổi
 * trang, và khối đọc ra khi cần.
 */

interface DiagramContext {
  page: number | null;
  /** Bộ dựng hình người dùng được chèn ở không gian này; máy chủ quyết định, không đoán. */
  engines: string[];
}

const context: DiagramContext = { page: null, engines: ["mermaid", "plantuml"] };

/** Ai đang quan tâm danh sách bộ dựng hình (danh sách lệnh gạch chéo). */
const listeners = new Set<() => void>();

export function setDiagramPage(page: number | null): void {
  context.page = page;
}

export function currentDiagramPage(): number | null {
  return context.page;
}

export function diagramEngines(): string[] {
  return context.engines;
}

export function setDiagramEngines(engines: string[]): void {
  context.engines = engines;
  listeners.forEach((listen) => listen());
}

export function onDiagramEnginesChanged(listen: () => void): () => void {
  listeners.add(listen);
  return () => listeners.delete(listen);
}

/**
 * Hỏi máy chủ không gian này còn cho chèn PlantUML không.
 *
 * Quản trị viên tắt PlantUML thì danh sách chỉ còn `["mermaid"]`, và lệnh chèn PlantUML biến
 * mất khỏi danh sách gạch chéo.
 */
export async function loadDiagramSettings(workspace: number): Promise<void> {
  try {
    const settings = await api.diagramSettings(workspace);
    setDiagramEngines(settings.engines);
  } catch {
    // Không hỏi được thì giữ nguyên danh sách đang có: thà hiện thừa một lệnh rồi bị máy chủ
    // từ chối, còn hơn giấu mất lệnh của một không gian vẫn đang bật PlantUML.
  }
}
