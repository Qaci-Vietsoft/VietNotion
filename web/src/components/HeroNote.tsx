import { useCreateBlockNote } from "@blocknote/react";
import { useEffect, useMemo, useRef, useState } from "react";

import { editorOptions } from "../editor/createEditor";
import { diagramEngines, setDiagramEngines, setDiagramPage } from "../editor/diagramRuntime";
import type { EditorBlock } from "../editor/serialize";
import { guestSlashCommands } from "../editor/slashCommands";
import { loadGuestNote, saveGuestNote } from "../guestNote";
import { EditorSurface } from "./EditorSurface";

/**
 * Ô viết thử ngay trên trang giới thiệu: đúng trình soạn thảo của trang thật, không cần tài khoản.
 *
 * Ghi chú dùng chung chỗ giữ tạm với màn "Viết thử" (`#/viet-thu`, `sessionStorage`), nên bấm
 * "Mở rộng" hay "Đăng nhập để lưu" đều mang theo phần vừa gõ. Chưa gõ gì thì chỉ hiện trang mẫu
 * và **không** ghi gì vào bộ nhớ: người chỉ xem qua sẽ không bị nhập trang mẫu vào tài khoản.
 */

const SAMPLE_TITLE = "Việc tuần này";

/** Trang mẫu: việc thường ngày của bất kỳ ai, đủ để thấy tiêu đề, việc cần làm và chữ đậm. */
const SAMPLE_DOC = [
  { type: "paragraph", content: [{ type: "text", text: "Gõ thử vào trang này: sửa, thêm dòng, đánh dấu việc đã xong.", styles: {} }] },
  { type: "checkListItem", props: { checked: true }, content: [{ type: "text", text: "Mua quà sinh nhật mẹ", styles: {} }] },
  { type: "checkListItem", props: { checked: false }, content: [{ type: "text", text: "Gọi thợ sửa máy giặt", styles: {} }] },
  { type: "checkListItem", props: { checked: false }, content: [{ type: "text", text: "Đặt vé xe về quê dịp Tết", styles: {} }] },
  {
    type: "paragraph",
    content: [
      { type: "text", text: "Gõ ", styles: {} },
      { type: "text", text: "/", styles: { bold: true } },
      { type: "text", text: " ở đầu dòng để chèn bảng, danh sách, công thức.", styles: {} },
    ],
  },
];

const SAVE_DELAY_MS = 400;

export function HeroNote() {
  const initial = useMemo(() => loadGuestNote(), []);
  const [title, setTitle] = useState(initial?.title ?? SAMPLE_TITLE);
  const titleRef = useRef(title);
  titleRef.current = title;
  const [touched, setTouched] = useState(initial !== null);
  const touchedRef = useRef(touched);
  touchedRef.current = touched;
  const [locked, setLocked] = useState<string | null>(null);
  const options = useMemo(
    () => editorOptions({ initialContent: (initial?.doc.length ? initial.doc : SAMPLE_DOC) as never }),
    [initial],
  );
  const editor = useCreateBlockNote(options, [options]);

  const persist = () => {
    if (!touchedRef.current) return;
    saveGuestNote({ title: titleRef.current, doc: editor.document as unknown as EditorBlock[] });
  };
  const persistRef = useRef(persist);
  persistRef.current = persist;

  // Sơ đồ: chỉ Mermaid (dựng trong trình duyệt); PlantUML cần máy chủ.
  useEffect(() => {
    const before = diagramEngines();
    setDiagramEngines(["mermaid"]);
    setDiagramPage(null);
    return () => setDiagramEngines(before);
  }, []);

  useEffect(() => {
    let timer: number | undefined;
    const unsubscribe = editor.onChange(() => {
      touchedRef.current = true;
      setTouched(true);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => persistRef.current(), SAVE_DELAY_MS);
    });
    return () => {
      window.clearTimeout(timer);
      persistRef.current();
      unsubscribe?.();
    };
  }, [editor]);

  return (
    <div className="vn-hero-note">
      <div className="vn-hero-paper">
        <div className="vn-hero-paper-bar">
          <span className="vn-hero-paper-state" role="status">
            {touched ? "Đã giữ tạm trong tab này" : "Trang thử, chưa lưu"}
          </span>
          <a className="vn-hero-paper-open" href="#/viet-thu" onClick={() => persistRef.current()}>
            Mở rộng
          </a>
        </div>
        <h2 className="vn-note-title vn-hero-paper-title">
          <input
            className="vn-title-input"
            aria-label="Tiêu đề ghi chú thử"
            value={title}
            placeholder="Không tên"
            onChange={(event) => {
              touchedRef.current = true;
              setTouched(true);
              setTitle(event.target.value);
              window.setTimeout(() => persistRef.current(), SAVE_DELAY_MS);
            }}
          />
        </h2>
        <div className="vn-editor-shell">
          <EditorSurface editor={editor} className="vn-editor" commands={(current) => guestSlashCommands(current, setLocked)} />
        </div>
      </div>
      <p className="vn-hero-note-foot">
        {locked ? (
          <>
            <strong>{locked}</strong> cần tài khoản.{" "}
          </>
        ) : touched ? (
          "Đóng tab là mất. "
        ) : (
          "Không cần tài khoản. "
        )}
        <a href="#/dang-nhap" onClick={() => persistRef.current()}>
          {touched || locked ? "Đăng nhập để lưu" : "Đăng nhập"}
        </a>
      </p>
    </div>
  );
}
