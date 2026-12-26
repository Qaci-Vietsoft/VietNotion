import { useEffect, useRef, useState, type ReactNode } from "react";

import { api, type ChatPassage, type ChatReply, type ChatResult, type ChatScope, type ChatSource } from "../api";
import { ModelBadge, modelName, useModelStatus, waitingText } from "./modelStatus";
import { Icon, ShieldCheck } from "./icons";

/**
 * Khung chat AI: hỏi đáp trên nội dung VietNotion, có dẫn nguồn.
 *
 * **Xin quyền trước khi đọc rộng ra**, như Claude hỏi trước khi đọc ra ngoài thư mục đang làm:
 * mặc định chỉ đọc trang đang mở. Khi trang không có câu trả lời, khung chat không tự đi đọc cả
 * không gian mà hỏi người dùng — cho phép một lần, cho phép suốt cuộc trò chuyện, hay thôi.
 * Đổi phạm vi rộng hơn bằng tay cũng phải qua đúng bước hỏi đó; thu hẹp thì không cần hỏi.
 *
 * Phạm vi rộng tới đâu thì máy chủ vẫn chỉ đọc trang người hỏi được xem, và mọi chữ gửi tới mô
 * hình đều đã che định danh — người dùng mở "Xem phần đã gửi" để tự kiểm.
 */

const ORDER: ChatScope[] = ["page", "workspace", "all"];

type Message =
  | { kind: "user"; text: string }
  // Nhãn phạm vi chốt lúc tạo tin nhắn: đổi không gian sau đó không được sửa lại lịch sử.
  | { kind: "ai"; reply: ChatReply; read: string }
  | { kind: "error"; text: string }
  | {
      kind: "permission";
      id: number;
      question: string | null;
      to: ChatScope;
      /** Phạm vi xin đọc, viết sẵn lúc hỏi — thẻ xin quyền là nhật ký, không được tự đổi chữ. */
      target: string;
      reason: "not-found" | "manual";
      resolved?: string;
    };

export function ChatPanel({
  workspace,
  workspaceName,
  page,
  pageTitle,
  onOpen,
  onClose,
}: {
  workspace: number;
  workspaceName: string;
  page: number | null;
  pageTitle: string | null;
  /** Mở trang; `block` là đoạn cần cuộn tới. */
  onOpen: (page: number, workspace: number, block?: number | null) => void;
  onClose: () => void;
}) {
  const [scope, setScope] = useState<ChatScope>(page !== null ? "page" : "workspace");
  // Phạm vi rộng nhất người dùng đã "cho phép suốt cuộc trò chuyện".
  const [granted, setGranted] = useState<ChatScope>(page !== null ? "page" : "workspace");
  const [messages, setMessages] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const model = useModelStatus();
  const log = useRef<HTMLDivElement>(null);
  const nextId = useRef(1);

  // Không còn trang nào mở thì phạm vi "trang" vô nghĩa: lùi về không gian.
  useEffect(() => {
    if (page === null && scope === "page") setScope("workspace");
  }, [page, scope]);

  useEffect(() => {
    log.current?.scrollTo?.({ top: log.current.scrollHeight });
  }, [messages, busy]);

  // Hai dạng nhãn: đầu câu viết hoa, giữa câu viết thường — nhưng tên riêng giữ nguyên hoa thường.
  const inSentence = (value: ChatScope): string =>
    value === "page"
      ? `trang “${pageTitle ?? "đang mở"}”`
      : value === "workspace"
        ? `không gian “${workspaceName}”`
        : "mọi không gian của bạn";
  const label = (value: ChatScope): string => {
    const text = inSentence(value);
    return text.charAt(0).toUpperCase() + text.slice(1);
  };

  const wider = (a: ChatScope, b: ChatScope) => ORDER.indexOf(a) > ORDER.indexOf(b);

  async function ask(question: string, at: ChatScope, echo: boolean) {
    if (echo) setMessages((list) => [...list, { kind: "user", text: question }]);
    setBusy(true);
    try {
      const reply = await api.chat({
        question,
        scope: at,
        page: at === "page" ? (page ?? undefined) : undefined,
        workspace: at === "workspace" ? workspace : undefined,
      });
      const next: Message[] = [{ kind: "ai", reply, read: label(at) }];
      if (reply.suggest_scope) {
        if (!wider(reply.suggest_scope, granted)) {
          // Đã được cho phép suốt cuộc trò chuyện: đọc rộng ra ngay, không hỏi lại.
          setMessages((list) => [...list, ...next]);
          await ask(question, reply.suggest_scope, false);
          return;
        }
        next.push({
          kind: "permission",
          id: nextId.current++,
          question,
          to: reply.suggest_scope,
          target: inSentence(reply.suggest_scope),
          reason: "not-found",
        });
      }
      setMessages((list) => [...list, ...next]);
    } catch (reason) {
      setMessages((list) => [
        ...list,
        { kind: "error", text: friendlyError(reason) },
      ]);
    } finally {
      setBusy(false);
    }
  }

  function send(text = draft) {
    const question = text.trim();
    if (!question || busy) return;
    setDraft("");
    void ask(question, scope, true);
  }

  function resolve(id: number, text: string) {
    setMessages((list) =>
      list.map((m) => (m.kind === "permission" && m.id === id ? { ...m, resolved: text } : m)),
    );
  }

  function allow(message: Extract<Message, { kind: "permission" }>, always: boolean) {
    resolve(
      message.id,
      always
        ? `Đã cho phép đọc ${message.target} trong cuộc trò chuyện này.`
        : `Đã cho phép một lần: ${message.target}.`,
    );
    if (always || message.reason === "manual") {
      setScope(message.to);
      if (wider(message.to, granted)) setGranted(message.to);
    }
    if (message.question) void ask(message.question, message.to, false);
  }

  function changeScope(next: ChatScope) {
    if (!wider(next, granted)) {
      setScope(next);
      return;
    }
    // Rộng hơn mức đã cho phép: hỏi trước, như lần đầu.
    setMessages((list) => [
      ...list,
      {
        kind: "permission",
        id: nextId.current++,
        question: null,
        to: next,
        target: inSentence(next),
        reason: "manual",
      },
    ]);
  }


  return (
    <aside className="vn-chat" aria-label="Hỏi VietNotion">
      <header className="vn-chat-head">
        <span className="vn-ai-mark" aria-hidden="true">✦</span>
        <strong>Hỏi VietNotion</strong>
        <ModelBadge status={model} />
        <button
          type="button"
          title="Cuộc trò chuyện mới"
          aria-label="Cuộc trò chuyện mới"
          onClick={() => {
            setMessages([]);
            setGranted(page !== null ? "page" : "workspace");
            setScope(page !== null ? "page" : "workspace");
          }}
        >
          ⟲
        </button>
        <button type="button" aria-label="Đóng khung chat" onClick={onClose}>
          ✕
        </button>
      </header>

      <div className="vn-chat-log" ref={log}>
        {messages.length === 0 ? (
          <div className="vn-chat-hello">
            <span className="vn-ai-mark" aria-hidden="true">✦</span>
            <h3>Mình giúp gì được?</h3>
            <p>
              Mình trả lời từ chính tài liệu của bạn và ghi rõ nguồn. Mặc định chỉ đọc{" "}
              {inSentence(scope)}; cần đọc rộng hơn mình sẽ hỏi trước.
            </p>
            <div className="vn-chat-suggest">
              {[
                "Tóm tắt ý chính trong ghi chú của mình",
                "Lập kế hoạch ôn thi học kỳ từ các trang mình có",
                "Giải thích lại phần mình ghi chưa rõ",
              ].map((example) => (
                <button key={example} type="button" onClick={() => send(example)}>
                  <span className="vn-nav-icon">↳</span>
                  {example}
                </button>
              ))}
            </div>
          </div>
        ) : null}

        {messages.map((message, index) => {
          if (message.kind === "user") {
            return (
              <div key={index} className="vn-msg-user">
                {message.text}
              </div>
            );
          }
          if (message.kind === "error") {
            return (
              <p key={index} className="vn-error" role="alert">
                {message.text}
              </p>
            );
          }
          if (message.kind === "permission") {
            return (
              <div key={index} className="vn-permission" role="group" aria-label="Xin phép đọc rộng hơn">
                <p>
                  {message.reason === "not-found" ? "Phạm vi hiện tại không có thông tin để trả lời. " : ""}
                  Cho phép mình đọc <strong>{message.target}</strong>? Mình chỉ đọc
                  những trang bạn có quyền xem, và phần gửi tới mô hình vẫn được che định danh.
                </p>
                {message.resolved ? (
                  <span className="vn-scope-tag">{message.resolved}</span>
                ) : (
                  <div className="vn-permission-actions">
                    {message.reason === "not-found" ? (
                      <>
                        <button type="button" className="is-primary" disabled={busy} onClick={() => allow(message, false)}>
                          Cho phép lần này
                        </button>
                        <button type="button" disabled={busy} onClick={() => allow(message, true)}>
                          Luôn cho phép trong cuộc trò chuyện
                        </button>
                      </>
                    ) : (
                      <button type="button" className="is-primary" disabled={busy} onClick={() => allow(message, true)}>
                        Cho phép
                      </button>
                    )}
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => resolve(message.id, `Giữ phạm vi ${inSentence(scope)}.`)}
                    >
                      Không
                    </button>
                  </div>
                )}
              </div>
            );
          }
          const { reply } = message;
          const results = reply.results ?? [];
          const count = results.reduce((sum, result) => sum + result.passages.length, 0);
          return (
            <div key={index} className="vn-msg-ai">
              <span className="vn-ai-mark" aria-hidden="true">✦</span>
              <div className="vn-msg-ai-body">
                <span className="vn-scope-tag">Đã đọc: {message.read}</span>
                {model?.kind === "model" && reply.answer && results.length > 0 ? (
                  <div className="vn-answer">
                    <p className="vn-answer-head">Trả lời ({modelName(model.model)}, dựa trên các nguồn bên dưới)</p>
                    <Answer text={reply.answer} sources={reply.sources} onOpen={(source) => onOpen(source.page_id, source.workspace_id)} />
                    <p className="vn-ai-note">Nội dung do AI tạo. Hãy đối chiếu với các trang được trích dẫn.</p>
                  </div>
                ) : null}
                {results.length === 0 ? (
                  <p>Không tìm thấy đoạn nào khớp câu hỏi trong phạm vi này.</p>
                ) : (
                  <>
                    <p className="vn-found">
                      Tìm thấy {count} đoạn trong {results.length} trang
                    </p>
                    <ol className="vn-results" aria-label="Kết quả tìm được">
                      {results.map((result) => (
                        <ResultCard
                          key={result.page_id}
                          result={result}
                          showWorkspace={reply.scope === "all"}
                          onOpen={(block) => onOpen(result.page_id, result.workspace_id, block)}
                        />
                      ))}
                    </ol>
                  </>
                )}
                <Guardrail reply={reply} />
              </div>
            </div>
          );
        })}
        {busy ? <p className="vn-typing">{model?.kind === "model" ? waitingText(model, "Đang đọc tài liệu và trả lời") : "Đang đọc tài liệu…"}</p> : null}
      </div>

      <form
        className="vn-composer"
        onSubmit={(event) => {
          event.preventDefault();
          send();
        }}
      >
        <textarea
          aria-label="Câu hỏi"
          placeholder="Hỏi về tài liệu của bạn…"
          value={draft}
          rows={2}
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={(event) => {
            // Enter gửi, Shift+Enter xuống dòng; không gửi khi bộ gõ tiếng Việt đang ghép chữ.
            if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
              event.preventDefault();
              send();
            }
          }}
        />
        <div className="vn-composer-row">
          <select
            aria-label="Phạm vi được đọc"
            value={scope}
            onChange={(event) => changeScope(event.target.value as ChatScope)}
          >
            {ORDER.filter((value) => value !== "page" || page !== null).map((value) => (
              <option key={value} value={value}>
                Phạm vi: {label(value)}
              </option>
            ))}
          </select>
          <span className="vn-spacer" />
          <button type="submit" className="vn-chat-send" aria-label="Gửi" disabled={busy || !draft.trim()}>
            ↑
          </button>
        </div>
      </form>

    </aside>
  );
}

/** Lời báo lỗi dễ hiểu cho học sinh: nói chuyện gì xảy ra và làm gì tiếp. */
function friendlyError(reason: unknown): string {
  const message = reason instanceof Error ? reason.message : "";
  if (/chưa được cấu hình/i.test(message)) {
    return "Trợ lý AI chưa được bật. Nhờ thầy cô hoặc bố mẹ bật trợ lý trong phần cài đặt AI nhé.";
  }
  return message || "Chưa hỏi được. Kiểm tra mạng rồi thử lại nhé.";
}

/** Thay `[n]` trong câu trả lời bằng nút trỏ tới nguồn số n. */
/** Một trang tìm được: tên trang, rồi các đoạn khớp với chữ khớp được tô đậm. */
function ResultCard({
  result,
  showWorkspace,
  onOpen,
}: {
  result: ChatResult;
  showWorkspace: boolean;
  onOpen: (block?: number | null) => void;
}) {
  return (
    <li className="vn-result">
      <button type="button" className="vn-result-head" onClick={() => onOpen(null)}>
        <span aria-hidden="true">📄</span>
        <strong>{result.title || "Trang không tên"}</strong>
        {showWorkspace ? <span className="vn-hint">· {result.workspace}</span> : null}
        <span className="vn-result-open" aria-hidden="true">↗</span>
      </button>
      {result.passages.map((passage, index) => (
        <button
          key={`${passage.block_id ?? "o"}-${index}`}
          type="button"
          className="vn-passage"
          title="Mở trang tại đoạn này"
          onClick={() => onOpen(passage.block_id)}
        >
          {highlight(passage)}
        </button>
      ))}
    </li>
  );
}

/** Ký hiệu Markdown đầu dòng (tiêu đề, gạch đầu dòng, số thứ tự, trích dẫn) không hiện ra. */
const PREFIX = /^(#{1,6}\s+|[-*]\s+(\[[ xX]\]\s+)?|\d+\.\s+|>\s*)/;

export function highlight(passage: ChatPassage): ReactNode[] {
  const cut = PREFIX.exec(passage.text)?.[0].length ?? 0;
  const text = passage.text.slice(cut);
  const parts: ReactNode[] = [];
  let at = 0;
  for (const [rawStart, rawEnd] of passage.marks) {
    const start = rawStart - cut;
    const end = rawEnd - cut;
    if (start < at || end > text.length || start >= end) continue;
    if (start > at) parts.push(text.slice(at, start));
    parts.push(<mark key={start}>{text.slice(start, end)}</mark>);
    at = end;
  }
  if (at < text.length) parts.push(text.slice(at));
  return parts;
}

/** Câu trả lời của mô hình; số nguồn [n] thành nút mở đúng trang nguồn. */
function Answer({
  text,
  sources,
  onOpen,
}: {
  text: string;
  sources: ChatSource[];
  onOpen: (source: ChatSource) => void;
}) {
  // Số nguồn: "[2]" hoặc gộp "[1, 6]" — mỗi số thành một nút mở đúng trang.
  const parts = text.split(/(\[\d+(?:\s*,\s*\d+)*\])/g);
  return (
    <p className="vn-answer-text">
      {parts.map((part, index) => {
        const match = /^\[(\d+(?:\s*,\s*\d+)*)\]$/.exec(part);
        if (!match) return <span key={index}>{part}</span>;
        const numbers = match[1].split(",").map((item) => Number(item.trim()));
        return numbers.map((n) => {
          const source = sources.find((item) => item.n === n);
          return source ? (
            <button key={`${index}-${n}`} type="button" className="vn-cite" title={source.title} onClick={() => onOpen(source)}>
              [{n}]
            </button>
          ) : (
            <span key={`${index}-${n}`}>[{n}]</span>
          );
        });
      })}
    </p>
  );
}


/**
 * Rào chắn đầu ra, hiện cho người đọc: định danh nào đã bị che một phần, và đúng văn bản đã gửi
 * cho mô hình (đã che) để ai cũng kiểm được tận mắt là không số thật nào rời hệ thống.
 */
function Guardrail({ reply }: { reply: ChatReply }) {
  const withheld = reply.guardrail?.withheld ?? [];
  if (withheld.length === 0 && !reply.prompt_sent) return null;
  return (
    <div className="vn-guard">
      {withheld.length > 0 ? (
        <p className="vn-guard-note">
          <Icon as={ShieldCheck} size={14} />
          <span>
            Đã ẩn bớt {joinVi(withheld.map((kind) => kind.toLowerCase()))} theo chính sách bảo vệ dữ liệu cá nhân.
            Mở trang nguồn để xem đầy đủ nếu bạn có quyền.
          </span>
        </p>
      ) : null}
      {reply.prompt_sent ? (
        <details className="vn-guard-sent">
          <summary>Văn bản đã gửi cho mô hình (đã che định danh)</summary>
          <pre>{reply.prompt_sent}</pre>
        </details>
      ) : null}
    </div>
  );
}

function joinVi(items: string[]): string {
  if (items.length <= 1) return items.join("");
  return `${items.slice(0, -1).join(", ")} và ${items[items.length - 1]}`;
}
