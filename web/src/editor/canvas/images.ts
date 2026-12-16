import { storedToken } from "../../api";

/** Ảnh trong bảng vẽ chỉ được lưu dưới dạng tham chiếu tới kho tệp của trang: `/api/attachments/<uuid>`. */
export const ATTACHMENT_REF = /^\/api\/attachments\/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export type FileMap = Record<string, string>;

export function parseFiles(raw: unknown): FileMap {
  if (typeof raw !== "string" || raw.trim() === "") return {};
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    return Object.fromEntries(Object.entries(parsed as Record<string, unknown>).filter(([, v]) => typeof v === "string" && ATTACHMENT_REF.test(v))) as FileMap;
  } catch {
    return {};
  }
}

/** Phần tử ảnh còn sống kèm `fileId` của nó. */
export function imageIds(elements: Array<Record<string, unknown>>): string[] {
  return elements.filter((e) => e.type === "image" && !e.isDeleted && typeof e.fileId === "string").map((e) => e.fileId as string);
}

/** Bỏ phần tử ảnh chưa có tham chiếu (tải lên chưa xong hoặc thất bại): máy chủ cũng sẽ bỏ chúng. */
export function withoutUnsavedImages<T extends Record<string, unknown>>(elements: T[], files: FileMap): T[] {
  return elements.filter((e) => e.type !== "image" || (typeof e.fileId === "string" && e.fileId in files));
}

export async function dataUrlToFile(dataURL: string, name: string): Promise<File> {
  const blob = await (await fetch(dataURL)).blob();
  return new File([blob], name, { type: blob.type || "application/octet-stream" });
}

export function blobToDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Tải một tệp đính kèm (cần token) thành `data:` URL để thư viện vẽ hiện được. */
export async function loadAttachment(reference: string): Promise<{ dataURL: string; mimeType: string }> {
  const token = storedToken();
  const response = await fetch(reference, token ? { headers: { authorization: `Bearer ${token}` } } : undefined);
  if (!response.ok) throw new Error(`attachment ${response.status}`);
  const blob = await response.blob();
  return { dataURL: await blobToDataUrl(blob), mimeType: blob.type };
}
