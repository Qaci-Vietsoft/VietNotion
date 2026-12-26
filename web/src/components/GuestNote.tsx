import { useCreateBlockNote } from "@blocknote/react";
import { useEffect, useMemo, useRef, useState } from "react";

import { editorOptions } from "../editor/createEditor";
import { diagramEngines, setDiagramEngines, setDiagramPage } from "../editor/diagramRuntime";
import type { EditorBlock } from "../editor/serialize";
import { guestSlashCommands } from "../editor/slashCommands";
import { clearGuestNote, defaultGuestTitle, hasGuestContent, loadGuestNote, saveGuestNote } from "../guestNote";
import { EditorSurface } from "./EditorSurface";
import { Panel } from "./Panel";
import { SkipLink } from "./SkipLink";
import { Logo } from "./Logo";
import { ThemeButton } from "./ThemeButton";

/** Tính năng chỉ có khi đăng nhập; bấm vào thì mời đăng nhập. */
const LOCKED = [
  { name: "Hỏi VietNotion (AI)", detail: "Hỏi tài liệu, viết, tóm tắt, dịch" },
  { name: "Chia sẻ & bình luận", detail: "Mời người khác, quyền xem/sửa, bình luận" },
  { name: "Bảng dữ liệu", detail: "Bảng, kanban, lịch, dòng thời gian" },
  { name: "Ảnh & tệp đính kèm", detail: "Chèn ảnh, tải tệp lên" },
  { name: "Nhiều trang & mẫu", detail: "Trang con, 45 mẫu tiếng Việt, xuất tệp" },
] as const;

const SAVE_DELAY_MS = 400;

/**
 * Màn "Viết thử" (`#/viet-thu`): viết một trang ghi chú khi chưa đăng nhập.
 *
 * Dùng đúng trình soạn thảo của trang thật nhưng không có kho tệp (không chèn ảnh), không PlantUML
 * (dựng ở máy chủ), không nhắc tên. Ghi chú chỉ nằm trong tab này (`sessionStorage`, xem
 * `guestNote.ts`); đăng nhập xong `App` chuyển nó thành trang riêng tư của tài khoản.
 */
export function GuestNote() {
  const initial = useMemo(() => loadGuestNote(), []);
  const [title, setTitle] = useState(initial?.title ?? defaultGuestTitle());
  const titleRef = useRef(title);
  titleRef.current = title;
  const titleBox = useRef<HTMLTextAreaElement>(null);
  // Ô tiêu đề tự giãn theo số dòng (tên dài trên điện thoại xuống dòng thay vì bị cắt), như trang thật.
  useEffect(() => {
    const box = titleBox.current;
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${box.scrollHeight}px`;
  }, [title]);
  const options = useMemo(
    () => editorOptions({ initialContent: initial?.doc.length ? (initial.doc as never) : undefined }),
    [initial],
  );
  const editor = useCreateBlockNote(options, [options]);
  const [hasContent, setHasContent] = useState(hasGuestContent(initial));
  const [tooBig, setTooBig] = useState(false);
  const [locked, setLocked] = useState<string | null>(null);
  const [leaving, setLeaving] = useState(false);
  /** Người dùng đã chọn "Xoá và thoát": đừng ghi lại ghi chú khi màn này đóng. */
  const discarded = useRef(false);

  const persist = () => {
    if (discarded.current) return;
    const doc = editor.document as unknown as EditorBlock[];
    setHasContent(hasGuestContent({ doc }) || titleRef.current.trim() !== defaultGuestTitle());
    setTooBig(!saveGuestNote({ title: titleRef.current, doc }));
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
      window.clearTimeout(timer);
      timer = window.setTimeout(() => persistRef.current(), SAVE_DELAY_MS);
    });
    return () => {
      window.clearTimeout(timer);
      persistRef.current();
      unsubscribe?.();
    };
  }, [editor]);

  useEffect(() => {
    const timer = window.setTimeout(() => persistRef.current(), SAVE_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [title]);

  // Đóng tab / tải trang khác khi đã viết gì đó: trình duyệt hỏi lại (iOS Safari bỏ qua sự kiện này,
  // nên dải thông báo ở đầu trang mới là lời nhắc chính).
  useEffect(() => {
    if (!hasContent) return;
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [hasContent]);

  const goHome = (event: React.MouseEvent) => {
    event.preventDefault();
    if (hasContent) setLeaving(true);
    else leave();
  };

  function leave() {
    discarded.current = true;
    clearGuestNote();
    window.location.hash = "#/";
  }

  function signIn() {
    persistRef.current();
    window.location.hash = "#/dang-nhap";
  }

  return (
    <div className="vn-guest">
      <SkipLink target="vn-guest-main" />
      <header className="vn-guest-top">
        <a className="vn-guest-brand" href="#/" onClick={goHome}>
          <Logo size={28} />
          VietNotion
        </a>
        <span className="vn-guest-badge">Viết thử</span>
        <span className="vn-guest-spacer" />
        <ThemeButton placement="down" />
        <a className="vn-btn vn-btn-primary vn-btn-sm" href="#/dang-nhap" onClick={(event) => (event.preventDefault(), signIn())}>
          Đăng nhập để lưu
        </a>
      </header>
      <p className={`vn-guest-notice${tooBig ? " is-warning" : ""}`} role="status">
        {tooBig
          ? "Ghi chú quá lớn để giữ tạm trong trình duyệt. Đăng nhập ngay để không mất phần vừa viết."
          : "Bạn đang viết thử. Ghi chú chỉ giữ tạm trong tab này: đóng tab là mất. Đăng nhập (Google hoặc email) để lưu vào tài khoản."}
      </p>
      <main id="vn-guest-main" className="vn-guest-body">
        <div className="vn-note">
          <h1 className="vn-note-title">
            <textarea
              ref={titleBox}
              className="vn-title-input"
              aria-label="Tiêu đề trang"
              rows={1}
              value={title}
              placeholder="Không tên"
              onChange={(event) => setTitle(event.target.value.replace(/\n/g, " "))}
            />
          </h1>
          <div className="vn-editor-shell">
            <EditorSurface editor={editor} className="vn-editor" commands={(current) => guestSlashCommands(current, setLocked)} />
          </div>
        </div>
        <aside className="vn-guest-more" aria-label="Có thêm khi đăng nhập">
          <h2>Có thêm khi đăng nhập</h2>
          <ul>
            {LOCKED.map((item) => (
              <li key={item.name}>
                <button type="button" onClick={() => setLocked(item.name)}>
                  <span aria-hidden="true">🔒</span>
                  <span>
                    <strong>{item.name}</strong>
                    <small>{item.detail}</small>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </aside>
      </main>
      {locked ? (
        <Panel
          title="Cần đăng nhập"
          onClose={() => setLocked(null)}
          footer={
            <>
              <button type="button" onClick={() => setLocked(null)}>
                Để sau
              </button>
              <button type="button" className="vn-primary" onClick={signIn}>
                Đăng nhập để dùng
              </button>
            </>
          }
        >
          <p>
            <strong>{locked}</strong> cần tài khoản VietNotion. Đăng nhập miễn phí bằng Google hoặc email; ghi chú bạn
            đang viết sẽ được lưu vào tài khoản.
          </p>
        </Panel>
      ) : null}
      {leaving ? (
        <Panel
          title="Thoát sẽ xoá ghi chú nháp"
          onClose={() => setLeaving(false)}
          footer={
            <>
              <button type="button" onClick={() => setLeaving(false)}>
                Ở lại
              </button>
              <button type="button" className="vn-danger" onClick={leave}>
                Xoá và thoát
              </button>
              <button type="button" className="vn-primary" onClick={signIn}>
                Đăng nhập để lưu
              </button>
            </>
          }
        >
          <p>Ghi chú này chưa được lưu vào tài khoản nào. Thoát bây giờ thì phần vừa viết sẽ mất.</p>
        </Panel>
      ) : null}
    </div>
  );
}
