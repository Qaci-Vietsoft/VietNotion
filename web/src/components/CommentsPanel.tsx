import { useCallback, useEffect, useRef, useState } from "react";

import { api, type PageComment } from "../api";

/**
 * Khung nhận xét bên phải trang (NOT-11.2): đọc, thêm, nhắc tên bằng `@`, đánh dấu đã giải quyết.
 *
 * Nhận xét neo theo **khối đang đặt con trỏ** (id khối máy chủ). Khối được nhận xét tô nền nhạt
 * bằng một quy tắc CSS sinh từ danh sách — không sửa DOM của trình soạn thảo, vì ProseMirror sẽ
 * ghi đè mọi thay đổi nó không biết.
 *
 * Quyền do máy chủ quyết: người có vai trò "xem" đọc được nhưng không có ô viết; người được nhắc
 * tên chỉ gợi ý trong số người có quyền xem trang.
 */

export interface Anchor {
  /** Id khối máy chủ; `null` nếu con trỏ đang ở khối chưa lưu hoặc ngoài trang. */
  id: number | null;
  text: string;
}

export function CommentsPanel({
  page,
  canComment,
  currentAnchor,
  focus,
  onClose,
  onChanged,
}: {
  page: number;
  canComment: boolean;
  /** Đọc khối đang đặt con trỏ đúng lúc gửi, không phải lúc mở khung. */
  currentAnchor: () => Anchor;
  /** Nhận xét cần cuộn tới (mở từ thông báo). */
  focus?: number | null;
  onClose: () => void;
  onChanged?: (open: PageComment[]) => void;
}) {
  const [comments, setComments] = useState<PageComment[] | null>(null);
  const [showResolved, setShowResolved] = useState(false);
  const [draft, setDraft] = useState("");
  const [mentions, setMentions] = useState<Array<{ id: number; name: string }>>([]);
  const [suggest, setSuggest] = useState<Array<{ id: number; name: string }>>([]);
  const [anchor, setAnchor] = useState<Anchor>({ id: null, text: "" });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  // Mỗi phím gõ gửi một yêu cầu gợi ý; trả lời về không theo thứ tự, nên chỉ nhận cái mới nhất.
  const asked = useRef(0);

  const load = useCallback(async () => {
    const list = await api.comments(page, showResolved);
    setComments(list);
    onChanged?.(list.filter((comment) => !comment.resolved));
  }, [page, showResolved, onChanged]);

  useEffect(() => {
    load().catch((reason: Error) => setError(reason.message));
  }, [load]);

  useEffect(() => {
    if (focus == null || !comments) return;
    document.getElementById(`vn-comment-${focus}`)?.scrollIntoView?.({ block: "center" });
  }, [focus, comments]);

  /** Gõ `@` rồi vài chữ: gợi ý người có quyền xem trang. */
  function onType(text: string) {
    setDraft(text);
    const caret = box.current?.selectionStart ?? text.length;
    const match = /@([^\s@]*)$/.exec(text.slice(0, caret));
    const ticket = ++asked.current;
    if (!match) {
      setSuggest([]);
      return;
    }
    api
      .mentionCandidates(page, match[1])
      .then((people) => {
        if (ticket !== asked.current) return;
        setSuggest(people.map((person) => ({ id: person.id, name: person.name.replace(/^dev:/, "") })));
      })
      .catch(() => ticket === asked.current && setSuggest([]));
  }

  function pick(person: { id: number; name: string }) {
    const caret = box.current?.selectionStart ?? draft.length;
    const before = draft.slice(0, caret).replace(/@([^\s@]*)$/, `@${person.name} `);
    setDraft(before + draft.slice(caret));
    setMentions((list) => (list.some((p) => p.id === person.id) ? list : [...list, person]));
    asked.current++;
    setSuggest([]);
    box.current?.focus();
  }

  function submit() {
    const content = draft.trim();
    if (!content) return;
    // Chỉ giữ người còn được nhắc trong nội dung cuối (người dùng có thể đã xoá "@Tên").
    const kept = mentions.filter((person) => content.includes(`@${person.name}`)).map((p) => p.id);
    setBusy(true);
    setError(null);
    api
      .addComment(page, { content, mentions: kept, ...(anchor.id !== null ? { block_id: anchor.id } : {}) })
      .then(() => {
        setDraft("");
        setMentions([]);
        return load();
      })
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  }

  const scrollTo = (block: number | null) => {
    if (block === null) return;
    document.querySelector(`.vn-editor [data-id="${block}"]`)?.scrollIntoView?.({ block: "center" });
  };

  const open = (comments ?? []).filter((comment) => !comment.resolved);

  return (
    <aside className="vn-chat vn-comments" aria-label="Nhận xét">
      <header className="vn-chat-head">
        <strong>Nhận xét{open.length ? ` (${open.length})` : ""}</strong>
        <label className="vn-hint vn-toggle">
          <input type="checkbox" checked={showResolved} onChange={(e) => setShowResolved(e.target.checked)} /> Cả đã giải quyết
        </label>
        <button type="button" aria-label="Đóng khung nhận xét" onClick={onClose}>
          ✕
        </button>
      </header>

      <div className="vn-chat-log">
        {error ? <p className="vn-error">{error}</p> : null}
        {comments === null ? <p className="vn-hint">Đang đọc nhận xét…</p> : null}
        {comments?.length === 0 ? (
          <p className="vn-hint">Chưa có nhận xét nào. Đặt con trỏ vào một đoạn rồi viết nhận xét bên dưới.</p>
        ) : null}
        {comments?.map((comment) => (
          <article
            key={comment.id}
            id={`vn-comment-${comment.id}`}
            className={`vn-comment${comment.resolved ? " is-resolved" : ""}${focus === comment.id ? " is-focused" : ""}`}
          >
            <header>
              <span className="vn-avatar" aria-hidden="true">{comment.author_name.slice(0, 1).toUpperCase()}</span>
              <strong>{comment.author_name}</strong>
              <span className="vn-hint">{comment.created}</span>
            </header>
            {comment.anchor_text ? (
              <button
                type="button"
                className="vn-comment-anchor"
                disabled={comment.block_id === null}
                title={comment.anchor_lost ? "Đoạn này đã bị xoá khỏi trang" : "Cuộn tới đoạn được nhận xét"}
                onClick={() => scrollTo(comment.block_id)}
              >
                {comment.anchor_lost ? "Đoạn đã bị xoá: " : ""}
                {comment.anchor_text.replace(/^(#+|[-*>]|\d+\.)\s*/, "")}
              </button>
            ) : null}
            <p>{highlight(comment.content)}</p>
            {canComment ? (
              <button
                type="button"
                className="vn-comment-resolve"
                onClick={() =>
                  api
                    .resolveComment(page, comment.id, !comment.resolved)
                    .then(() => load())
                    .catch((reason: Error) => setError(reason.message))
                }
              >
                {comment.resolved ? "Mở lại" : "✓ Giải quyết"}
              </button>
            ) : null}
          </article>
        ))}
      </div>

      {canComment ? (
        <form
          className="vn-composer"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
        >
          <span className="vn-hint vn-comment-target">
            {anchor.id !== null ? `Về đoạn: “${anchor.text.replace(/^(#+|[-*>]|\d+\.)\s*/, "").slice(0, 60)}”` : "Nhận xét chung cho trang"}
          </span>
          <textarea
            ref={box}
            aria-label="Viết nhận xét"
            placeholder="Viết nhận xét, gõ @ để nhắc tên…"
            rows={2}
            value={draft}
            onFocus={() => setAnchor(currentAnchor())}
            onChange={(event) => onType(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing && suggest.length === 0) {
                event.preventDefault();
                submit();
              }
            }}
          />
          {suggest.length ? (
            <ul className="vn-mention-list" role="listbox" aria-label="Gợi ý người để nhắc">
              {suggest.map((person) => (
                <li key={person.id}>
                  <button type="button" role="option" aria-selected="false" onMouseDown={(e) => e.preventDefault()} onClick={() => pick(person)}>
                    @{person.name}
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
          <div className="vn-composer-row">
            <span className="vn-spacer" />
            <button type="submit" className="vn-chat-send" aria-label="Gửi nhận xét" disabled={busy || !draft.trim()}>
              ↑
            </button>
          </div>
        </form>
      ) : (
        <p className="vn-hint vn-composer">Bạn chỉ có quyền xem trang này nên không viết được nhận xét.</p>
      )}
    </aside>
  );
}

/** Tô đậm phần "@Tên" trong nhận xét. */
function highlight(text: string) {
  return text.split(/(@[^\s@]+)/g).map((part, index) =>
    part.startsWith("@") ? (
      <strong key={index} className="vn-mention">
        {part}
      </strong>
    ) : (
      part
    ),
  );
}
