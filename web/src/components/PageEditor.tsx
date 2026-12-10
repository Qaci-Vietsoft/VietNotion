import { EditorContent, useEditor } from "@tiptap/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { api } from "../api";
import { buildExtensions } from "../editor/extensions";
import { blocksToDoc, docToBlocks, type ServerBlock } from "../editor/serialize";
import { SlashMenuController } from "../editor/slashMenu";
import { savePage } from "../pageSync";
import { SlashMenuView } from "./SlashMenuView";

type SaveState = "idle" | "saving" | "saved" | "error";

/** Khoảng chờ trước khi tự lưu, tính từ lần sửa cuối. */
const AUTOSAVE_DELAY_MS = 900;

export function PageEditor({ page, title }: { page: number; title: string }) {
  const controller = useMemo(() => new SlashMenuController(), []);
  const extensions = useMemo(() => buildExtensions(controller), [controller]);
  const saved = useRef<ServerBlock[]>([]);
  const timer = useRef<number | undefined>(undefined);
  const [state, setState] = useState<SaveState>("idle");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const editor = useEditor({ extensions, content: "<p></p>" }, [extensions]);

  const flush = useCallback(async () => {
    if (!editor) return;
    setState("saving");
    try {
      saved.current = await savePage(page, saved.current, docToBlocks(editor.getJSON()));
      setState("saved");
      setError(null);
    } catch (reason) {
      setState("error");
      setError(reason instanceof Error ? reason.message : "Lưu không xong");
    }
  }, [editor, page]);

  // Nạp nội dung mỗi khi đổi trang.
  useEffect(() => {
    if (!editor) return;
    let cancelled = false;
    setLoading(true);
    api
      .blocks(page)
      .then((blocks) => {
        if (cancelled) return;
        saved.current = blocks;
        editor.commands.setContent(blocksToDoc(blocks), false);
        setState("idle");
        setError(null);
      })
      .catch((reason: Error) => !cancelled && setError(reason.message))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [editor, page]);

  // Tự lưu sau khi người dùng ngừng gõ. Không lưu trong lúc bộ gõ đang ghép chữ.
  useEffect(() => {
    if (!editor) return;
    const onUpdate = () => {
      if (editor.view.composing) return;
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void flush(), AUTOSAVE_DELAY_MS);
    };
    editor.on("update", onUpdate);
    return () => {
      editor.off("update", onUpdate);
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
        </div>
      </header>
      {error ? <p className="vn-error">{error}</p> : null}
      <div className="vn-editor-shell">
        <EditorContent editor={editor} className="vn-editor" />
        <SlashMenuView controller={controller} />
      </div>
    </section>
  );
}
