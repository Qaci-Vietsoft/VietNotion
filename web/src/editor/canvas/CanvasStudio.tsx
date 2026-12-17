import "./assetPath";
import "@excalidraw/excalidraw/index.css";

import { Excalidraw, exportToSvg, MainMenu } from "@excalidraw/excalidraw";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { useTheme } from "../../theme";
import { densestCluster, shouldOfferReturn, type SceneElement } from "./densest";
import { dataUrlToFile, imageIds, loadAttachment, withoutUnsavedImages, type FileMap } from "./images";

/**
 * Bảng vẽ tự do toàn màn hình: không gian vô tận để viết và vẽ thoải mái, mọi công cụ cơ bản của một
 * bảng trắng (bút, hình, mũi tên, chữ, tẩy, kéo thả, thu phóng). Đi xa khỏi chỗ chính thì có nút
 * "Về tâm" đưa về nơi có nhiều chữ nhất.
 *
 * Tải lười (cả thư viện vẽ chỉ nạp khi mở bảng vẽ), phông chữ phục vụ từ chính máy chủ — không có yêu
 * cầu nào ra CDN bên ngoài. Khung nhúng bị tắt (tải nội dung từ nơi khác). Ảnh được phép nhưng **không
 * bao giờ nằm trong bảng vẽ**: mỗi ảnh được tải lên kho tệp của trang, bảng vẽ chỉ giữ tham chiếu
 * `/api/attachments/<id>` (bản đồ `files`).
 */

// Giao diện của thư viện vẽ (tên công cụ, gợi ý) hiện bằng tiếng Anh; chữ người dùng gõ vào bảng vẽ
// thì đủ tiếng Việt. Đường dẫn phông đặt ở `./assetPath` (nạp trước thư viện).

type Element = SceneElement & Record<string, unknown>;
interface Api {
  scrollToContent: (target?: readonly unknown[], opts?: { fitToContent?: boolean; animate?: boolean; duration?: number; viewportZoomFactor?: number }) => void;
  addFiles: (files: Array<{ id: string; dataURL: string; mimeType: string; created: number }>) => void;
  getFiles: () => Record<string, { id: string; dataURL: string; mimeType: string }>;
  updateScene: (scene: { appState?: Record<string, unknown> }) => void;
  getAppState: () => { scrollX: number; scrollY: number; width: number; height: number; zoom: { value: number } };
}

const SAVE_DELAY_MS = 1200;
/** Bản xem trước lớn hơn mức này thì bỏ (máy chủ cũng từ chối): khối hiện chỗ trống để mở. */
const MAX_PREVIEW = 280_000;
const PEN_KEY = "vietnotion.canvas.pen";

function storedPen(): boolean {
  try {
    return window.localStorage.getItem(PEN_KEY) === "1";
  } catch {
    return false;
  }
}

export interface CanvasStudioProps {
  initial: Element[];
  editable: boolean;
  caption: string;
  onCaption: (caption: string) => void;
  /** Bản đồ `fileId → /api/attachments/<id>` của các ảnh đã tải lên. */
  files: FileMap;
  /** Tải một ảnh lên kho tệp của trang, trả tham chiếu. */
  /** Tải ảnh lên kho tệp của trang. Không có (viết thử khi chưa đăng nhập) thì tắt công cụ chèn ảnh. */
  upload?: (file: File) => Promise<string>;
  /** Gọi (đã gom) mỗi khi nội dung đổi: phần tử còn sống, bản xem trước SVG (hoặc rỗng) và bản đồ ảnh. */
  onSave: (elements: Element[], preview: string, files: FileMap) => void;
  onClose: () => void;
}

async function previewOf(elements: Element[], files: ReturnType<Api["getFiles"]>): Promise<string> {
  if (!elements.length) return "";
  const render = async (list: Element[]) => {
    const svg = await exportToSvg({
      elements: list as never,
      appState: { exportBackground: true, viewBackgroundColor: "#ffffff" } as never,
      files: files as never,
      exportPadding: 16,
      skipInliningFonts: true,
    } as never);
    return new XMLSerializer().serializeToString(svg);
  };
  try {
    const full = await render(elements);
    if (full.length <= MAX_PREVIEW) return full;
    // Ảnh nhúng làm bản xem trước quá nặng: vẽ lại không có ảnh còn hơn để trống.
    const lite = elements.filter((e) => e.type !== "image");
    if (lite.length === elements.length || lite.length === 0) return "";
    const text = await render(lite);
    return text.length <= MAX_PREVIEW ? text : "";
  } catch {
    return "";
  }
}

export default function CanvasStudio({ initial, editable, caption, files, upload, onCaption, onSave, onClose }: CanvasStudioProps) {
  const [api, setApi] = useState<Api | null>(null);
  const [away, setAway] = useState(false);
  const [state, setState] = useState<"saved" | "saving">("saved");
  const [text, setText] = useState(caption);
  const { effective } = useTheme();
  const [pen, setPen] = useState(storedPen);
  const [imageError, setImageError] = useState(false);
  const refs = useRef<FileMap>(files);
  const pending = useRef(new Map<string, Promise<void>>());
  const latest = useRef<Element[]>(initial);
  const keyOf = (list: Element[]) => JSON.stringify(list) + JSON.stringify(refs.current);
  const savedKey = useRef(JSON.stringify(initial) + JSON.stringify(files));
  const timer = useRef<number | undefined>(undefined);
  const cluster = useRef<ReturnType<typeof densestCluster>>(densestCluster(initial));

  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    // Chờ các ảnh đang tải lên xong để lưu kèm tham chiếu của chúng.
    await Promise.all([...pending.current.values()]);
    const live = withoutUnsavedImages(latest.current, refs.current);
    const key = keyOf(live);
    if (key === savedKey.current) {
      setState("saved");
      return;
    }
    savedKey.current = key;
    const used = Object.fromEntries(imageIds(live).map((id) => [id, refs.current[id]]));
    onSave(live, await previewOf(live, api?.getFiles() ?? {}), used);
    setState("saved");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [onSave, api]);

  // Thoát (nút Quay lại, đóng tab, gỡ khối) thì ghi nốt phần chưa lưu.
  useEffect(() => () => void flush(), [flush]);

  const initialData = useMemo(
    () => ({
      // Bỏ khóa thứ tự (`index`) để thư viện tự cấp lại theo thứ tự trong mảng. Một khóa sai (dữ liệu
      // cũ hoặc nhập tay) làm thư viện ném lỗi và treo mãi ở "Loading scene…" — treo vĩnh viễn là
      // hành vi tệ hơn nhiều so với việc cấp lại thứ tự lớp.
      elements: initial.map((element) => ({ ...element, index: null })) as never,
      appState: {
        viewBackgroundColor: "#ffffff",
        activeTool: editable ? { type: "freedraw", customType: null, lastActiveTool: null, locked: false } : undefined,
        currentItemFontFamily: 2,
        penMode: pen,
      } as never,
      // Không tự "vừa mọi thứ": vài nét lẻ ở xa sẽ đẩy cả khung nhìn ra giữa khoảng trống. Mở bảng ngay
      // tại cụm nhiều nội dung nhất (xem hiệu ứng `api` bên dưới).
      scrollToContent: false,
    }),
    // Chỉ dùng lúc mở; sau đó thư viện giữ trạng thái.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  // Mở bảng đã có nội dung: đặt khung nhìn vào cụm nhiều chữ nhất, rộng vừa đủ thấy cả cụm.
  const opened = useRef(false);
  useEffect(() => {
    if (!api || opened.current) return;
    opened.current = true;
    // Nạp lại ảnh đã lưu từ kho tệp của trang.
    const wanted = imageIds(initial).filter((id) => refs.current[id]);
    void Promise.all(
      wanted.map(async (id) => {
        try {
          const { dataURL, mimeType } = await loadAttachment(refs.current[id]);
          api.addFiles([{ id, dataURL, mimeType, created: Date.now() }]);
        } catch {
          setImageError(true);
        }
      }),
    );
    const found = densestCluster(initial);
    if (found) api.scrollToContent(found.members as never, { fitToContent: true, animate: false, viewportZoomFactor: 0.7 } as never);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [api]);

  const goToCenter = () => {
    const found = densestCluster(latest.current);
    if (!found || !api) return;
    api.scrollToContent(found.members as never, { fitToContent: false, animate: true, duration: 400 });
  };

  return (
    <div className="vn-canvas-studio" role="dialog" aria-label="Bảng vẽ tự do">
      <header className="vn-canvas-bar">
        <button type="button" onClick={() => void flush().then(onClose)}>
          ← Quay lại trang
        </button>
        {editable ? (
          <input
            aria-label="Chú thích bảng vẽ"
            placeholder="Chú thích (để tìm kiếm và AI đọc được): ví dụ Sơ đồ luồng duyệt nghỉ phép"
            value={text}
            onChange={(event) => setText(event.target.value)}
            onBlur={() => text !== caption && onCaption(text)}
          />
        ) : (
          <strong>{caption || "Bảng vẽ tự do"}</strong>
        )}
        {editable ? (
          <button
            type="button"
            className="vn-canvas-pen"
            aria-pressed={pen}
            title="Chế độ bút: chỉ bút cảm ứng mới vẽ, ngón tay dùng để cuộn và thu phóng (chống chạm nhầm lòng bàn tay)"
            onClick={() => {
              const next = !pen;
              setPen(next);
              api?.updateScene({ appState: { penMode: next } });
              try {
                window.localStorage.setItem(PEN_KEY, next ? "1" : "0");
              } catch {
                /* chế độ riêng tư: chỉ áp dụng cho phiên này */
              }
            }}
          >
            ✒ Chế độ bút
          </button>
        ) : null}
        <span className="vn-hint" role="status">
          {imageError ? "Có ảnh không tải được · " : ""}
          {editable ? (state === "saving" ? "Đang lưu…" : "Đã lưu") : "Chỉ xem"}
        </span>
      </header>
      <div className="vn-canvas-area">
        <Excalidraw
          excalidrawAPI={(value) => setApi(value as unknown as Api)}
          initialData={initialData}
          viewModeEnabled={!editable}
          theme={effective}
          renderTopRightUI={() => null}
          validateEmbeddable={() => false}
          UIOptions={{ tools: { image: Boolean(upload) }, canvasActions: { loadScene: false, saveToActiveFile: false, toggleTheme: false } }}
          onChange={(elements, appState, binary) => {
            const live = (elements as unknown as Element[]).filter((e) => !e.isDeleted);
            latest.current = live;
            // Ảnh mới chèn: tải lên kho tệp của trang, chỉ lưu tham chiếu.
            if (editable && upload) {
              for (const id of imageIds(live)) {
                const file = (binary as Record<string, { dataURL: string; mimeType: string }>)[id];
                if (!file || refs.current[id] || pending.current.has(id)) continue;
                const task = dataUrlToFile(file.dataURL, `bang-ve-${id}.${file.mimeType.split("/")[1] ?? "png"}`)
                  .then((blob) => upload(blob))
                  .then((reference) => {
                    refs.current = { ...refs.current, [id]: reference };
                    setImageError(false);
                    window.clearTimeout(timer.current);
                    timer.current = window.setTimeout(() => void flush(), SAVE_DELAY_MS);
                  })
                  .catch(() => setImageError(true))
                  .finally(() => pending.current.delete(id));
                pending.current.set(id, task);
              }
            }
            cluster.current = densestCluster(live);
            const view = { scrollX: appState.scrollX, scrollY: appState.scrollY, width: appState.width, height: appState.height, zoom: appState.zoom.value };
            setAway(Boolean(cluster.current) && shouldOfferReturn(view, cluster.current!.center));
            if (!editable) return;
            if (keyOf(withoutUnsavedImages(live, refs.current)) !== savedKey.current) {
              setState("saving");
              window.clearTimeout(timer.current);
              timer.current = window.setTimeout(() => void flush(), SAVE_DELAY_MS);
            }
          }}
        >
          <MainMenu>
            <MainMenu.DefaultItems.SaveAsImage />
            <MainMenu.DefaultItems.SearchMenu />
            <MainMenu.DefaultItems.Help />
            {editable ? <MainMenu.DefaultItems.ClearCanvas /> : null}
            <MainMenu.Separator />
            <MainMenu.DefaultItems.ChangeCanvasBackground />
          </MainMenu>
        </Excalidraw>
        {away ? (
          <button type="button" className="vn-canvas-home" onClick={goToCenter}>
            ⌖ Về tâm
          </button>
        ) : null}
      </div>
    </div>
  );
}
