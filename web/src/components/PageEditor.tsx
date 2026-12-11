import { useCreateBlockNote } from "@blocknote/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { api, type PageRef } from "../api";
import { editorOptions } from "../editor/createEditor";
import { blocksToDoc, docToBlocks, type ServerBlock } from "../editor/serialize";
import type { VietNotionPartialBlock } from "../editor/schema";
import { setDiagramPage } from "../editor/diagramRuntime";
import { savePage } from "../pageSync";
import { AssistantPanel } from "./AssistantPanel";
import { EditorSurface } from "./EditorSurface";
import { HistoryPanel } from "./HistoryPanel";
import { ImportPanel } from "./ImportPanel";
import { LinksPanel } from "./LinksPanel";

type SaveState = "idle" | "saving" | "saved" | "error";

/** Khoảng chờ trước khi tự lưu, tính từ lần sửa cuối. */
const AUTOSAVE_DELAY_MS = 900;

export function PageEditor({
  page,
  title,
  pages,
  onOpen,
  onImported,
}: {
  page: number;
  title: string;
  /** Mọi trang trong không gian, để chọn đích khi thêm liên kết. */
  pages: PageRef[];
  onOpen: (page: number) => void;
  /** Nhập tệp tạo ra trang con mới, nên cây trang bên trái phải đọc lại. */
  onImported?: () => void;
}) {
  const saved = useRef<ServerBlock[]>([]);
  const timer = useRef<number | undefined>(undefined);
  const [state, setState] = useState<SaveState>("idle");
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [history, setHistory] = useState(false);
  const [importing, setImporting] = useState(false);
  const [assistant, setAssistant] = useState(false);
  const [lastEdit, setLastEdit] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);

  // Tải ảnh lên kho tệp của trang. Khối ảnh của BlockNote nhận lại chính tham chiếu đó, nên nội
  // dung trang vẫn chỉ giữ tham chiếu — máy chủ từ chối `data:`.
  const pageRef = useRef(page);
  pageRef.current = page;
  const upload = useCallback(
    (file: File) => api.uploadAttachment(pageRef.current, file),
    [],
  );

  const options = useMemo(() => editorOptions({ upload }), [upload]);
  const editor = useCreateBlockNote(options, [options]);

  /** Nạp lại khối từ máy chủ: dùng sau khôi phục phiên bản và sau khi AI chèn hoặc hoàn tác. */
  const reloadBlocks = useCallback(async () => {
    const blocks = await api.blocks(page);
    saved.current = blocks;
    editor.replaceBlocks(editor.document, blocksToDoc(blocks) as VietNotionPartialBlock[]);
  }, [editor, page]);

  const flush = useCallback(async () => {
    setState("saving");
    try {
      saved.current = await savePage(page, saved.current, docToBlocks(editor.document));
      setState("saved");
      setError(null);
    } catch (reason) {
      setState("error");
      setError(reason instanceof Error ? reason.message : "Lưu không xong");
    }
  }, [editor, page]);

  // Khối sơ đồ PlantUML dựng ở máy chủ nên cần biết nó đang ở trang nào.
  useEffect(() => {
    setDiagramPage(page);
    return () => setDiagramPage(null);
  }, [page]);

  // Nạp nội dung mỗi khi đổi trang.
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .blocks(page)
      .then((blocks) => {
        if (cancelled) return;
        saved.current = blocks;
        editor.replaceBlocks(
          editor.document,
          blocksToDoc(blocks) as VietNotionPartialBlock[],
        );
        setState("idle");
        setError(null);
      })
      .catch((reason: Error) => !cancelled && setError(reason.message))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [editor, page]);

  // Tự lưu sau khi người dùng ngừng gõ. Không lưu trong lúc bộ gõ đang ghép chữ: lưu giữa lúc
  // ghép chữ sẽ vẽ lại khối đang soạn và làm mất âm tiết.
  useEffect(() => {
    const unsubscribe = editor.onChange(() => {
      if (editor.prosemirrorView?.composing) return;
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void flush(), AUTOSAVE_DELAY_MS);
    });
    return () => {
      unsubscribe?.();
      window.clearTimeout(timer.current);
    };
  }, [editor, flush]);

  async function download(format: "markdown" | "html" | "pdf") {
    try {
      const body = await api.exportPage(page, format);
      const extension = format === "markdown" ? "md" : format;
      const name = `${title.replace(/[^\p{L}\p{N}]+/gu, "-")}.${extension}`;
      let blob: Blob;
      if (format === "pdf") {
        // `export/pdf` trả JSON với tệp nằm ở `content_base64`, không phải byte thô.
        const binary = atob(body.content_base64 ?? "");
        const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
        blob = new Blob([bytes], { type: "application/pdf" });
      } else {
        blob = new Blob([body.content ?? ""], {
          type: format === "html" ? "text/html" : "text/markdown",
        });
      }
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = name;
      link.click();
      URL.revokeObjectURL(url);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Xuất không xong");
    }
  }

  return (
    <section className="vn-page">
      <header className="vn-page-head">
        <h1>{title}</h1>
        <div className="vn-page-tools">
          <span className="vn-save-state" data-state={state}>
            {state === "saving"
              ? "Đang lưu…"
              : state === "saved"
                ? "Đã lưu"
                : state === "error"
                  ? "Lỗi lưu"
                  : loading
                    ? "Đang mở…"
                    : "Sẵn sàng"}
          </span>
          <button type="button" onClick={() => void flush()}>
            Lưu ngay
          </button>
          <button type="button" onClick={() => void download("markdown")}>
            Xuất Markdown
          </button>
          <button type="button" onClick={() => void download("html")}>
            Xuất HTML
          </button>
          <button type="button" onClick={() => void download("pdf")}>
            Xuất PDF
          </button>
          <button type="button" onClick={() => setAssistant(true)}>
            Trợ lý AI
          </button>
          {lastEdit !== null ? (
            <button
              type="button"
              onClick={() => {
                api
                  .undoAiEdit(page, lastEdit)
                  .then((result) => {
                    setLastEdit(null);
                    setNote(`Đã bỏ ${result.removed_block_ids.length} khối do AI chèn.`);
                    return reloadBlocks();
                  })
                  .catch((reason: Error) => setError(reason.message));
              }}
            >
              Hoàn tác gợi ý
            </button>
          ) : null}
          <button type="button" onClick={() => setImporting(true)}>
            Nhập tệp
          </button>
          <button type="button" onClick={() => setHistory(true)}>
            Lịch sử
          </button>
          <button
            type="button"
            title="Biến cả cây trang này thành mẫu, dùng lại được ở “Từ mẫu”"
            onClick={() => {
              api
                .markTemplate(page, true)
                .then((result) =>
                  setNote(`Đã đánh dấu ${result.marked} trang làm mẫu.`),
                )
                .catch((reason: Error) => setError(reason.message));
            }}
          >
            Đánh dấu làm mẫu
          </button>
        </div>
      </header>
      {error ? <p className="vn-error">{error}</p> : null}
      {note ? (
        <p className="vn-notice" role="status">
          <span>{note}</span>
          <button type="button" onClick={() => setNote(null)}>
            Đóng
          </button>
        </p>
      ) : null}
      <div className="vn-editor-shell">
        <EditorSurface editor={editor} className="vn-editor" />
      </div>
      <LinksPanel page={page} pages={pages} onOpen={onOpen} />
      {assistant ? (
        <AssistantPanel
          page={page}
          blocks={saved.current}
          onClose={() => setAssistant(false)}
          onApplied={(message, edit) => {
            setAssistant(false);
            setNote(message);
            setLastEdit(edit);
            void reloadBlocks();
          }}
        />
      ) : null}
      {importing ? (
        <ImportPanel
          page={page}
          onClose={() => setImporting(false)}
          onFinished={(message) => {
            setImporting(false);
            setNote(message);
            onImported?.();
          }}
        />
      ) : null}
      {history ? (
        <HistoryPanel
          page={page}
          onClose={() => setHistory(false)}
          onRestored={(message) => {
            setHistory(false);
            setNote(message);
            // Nội dung trang vừa đổi dưới máy chủ, nên nạp lại thay vì tin vào bản trong tay.
            void reloadBlocks();
          }}
        />
      ) : null}
    </section>
  );
}
