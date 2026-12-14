import "./assetPath";
import "@excalidraw/excalidraw/index.css";

import { Excalidraw, exportToSvg } from "@excalidraw/excalidraw";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { densestCluster, shouldOfferReturn, type SceneElement } from "./densest";

/**
 * Bảng vẽ tự do toàn màn hình: không gian vô tận để viết và vẽ thoải mái, mọi công cụ cơ bản của một
 * bảng trắng (bút, hình, mũi tên, chữ, tẩy, kéo thả, thu phóng). Đi xa khỏi chỗ chính thì có nút
 * "Về tâm" đưa về nơi có nhiều chữ nhất.
 *
 * Tải lười (cả thư viện vẽ chỉ nạp khi mở bảng vẽ), phông chữ phục vụ từ chính máy chủ — không có yêu
 * cầu nào ra CDN bên ngoài. Ảnh và khung nhúng bị tắt: chúng tải nội dung từ nơi khác.
 */

// Giao diện của thư viện vẽ (tên công cụ, gợi ý) hiện bằng tiếng Anh; chữ người dùng gõ vào bảng vẽ
// thì đủ tiếng Việt. Đường dẫn phông đặt ở `./assetPath` (nạp trước thư viện).

type Element = SceneElement & Record<string, unknown>;
interface Api {
  scrollToContent: (target?: readonly unknown[], opts?: { fitToContent?: boolean; animate?: boolean; duration?: number; viewportZoomFactor?: number }) => void;
  getAppState: () => { scrollX: number; scrollY: number; width: number; height: number; zoom: { value: number } };
}

const SAVE_DELAY_MS = 1200;
/** Bản xem trước lớn hơn mức này thì bỏ (máy chủ cũng từ chối): khối hiện chỗ trống để mở. */
const MAX_PREVIEW = 280_000;

export interface CanvasStudioProps {
  initial: Element[];
  editable: boolean;
  caption: string;
  onCaption: (caption: string) => void;
  /** Gọi (đã gom) mỗi khi nội dung đổi: danh sách phần tử còn sống và bản xem trước SVG (hoặc rỗng). */
  onSave: (elements: Element[], preview: string) => void;
  onClose: () => void;
}

async function previewOf(elements: Element[]): Promise<string> {
  if (!elements.length) return "";
  try {
    const svg = await exportToSvg({
      elements: elements as never,
      appState: { exportBackground: true, viewBackgroundColor: "#ffffff" } as never,
      files: null,
      exportPadding: 16,
      skipInliningFonts: true,
    } as never);
    const text = new XMLSerializer().serializeToString(svg);
    return text.length <= MAX_PREVIEW ? text : "";
  } catch {
    return "";
  }
}

export default function CanvasStudio({ initial, editable, caption, onCaption, onSave, onClose }: CanvasStudioProps) {
  const [api, setApi] = useState<Api | null>(null);
  const [away, setAway] = useState(false);
  const [state, setState] = useState<"saved" | "saving">("saved");
  const [text, setText] = useState(caption);
  const latest = useRef<Element[]>(initial);
  const savedKey = useRef(JSON.stringify(initial));
  const timer = useRef<number | undefined>(undefined);
  const cluster = useRef<ReturnType<typeof densestCluster>>(densestCluster(initial));

  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    const live = latest.current;
    const key = JSON.stringify(live);
    if (key === savedKey.current) return;
    savedKey.current = key;
    onSave(live, await previewOf(live));
    setState("saved");
  }, [onSave]);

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
        <span className="vn-hint" role="status">
          {editable ? (state === "saving" ? "Đang lưu…" : "Đã lưu") : "Chỉ xem"}
        </span>
      </header>
      <div className="vn-canvas-area">
        <Excalidraw
          excalidrawAPI={(value) => setApi(value as unknown as Api)}
          initialData={initialData}
          viewModeEnabled={!editable}
          validateEmbeddable={() => false}
          UIOptions={{ tools: { image: false }, canvasActions: { loadScene: false, saveToActiveFile: false, toggleTheme: false } }}
          onChange={(elements, appState) => {
            const live = (elements as unknown as Element[]).filter((e) => !e.isDeleted);
            latest.current = live;
            cluster.current = densestCluster(live);
            const view = { scrollX: appState.scrollX, scrollY: appState.scrollY, width: appState.width, height: appState.height, zoom: appState.zoom.value };
            setAway(Boolean(cluster.current) && shouldOfferReturn(view, cluster.current!.center));
            if (!editable) return;
            if (JSON.stringify(live) !== savedKey.current) {
              setState("saving");
              window.clearTimeout(timer.current);
              timer.current = window.setTimeout(() => void flush(), SAVE_DELAY_MS);
            }
          }}
        />
        {away ? (
          <button type="button" className="vn-canvas-home" onClick={goToCenter}>
            ⌖ Về tâm
          </button>
        ) : null}
      </div>
    </div>
  );
}
