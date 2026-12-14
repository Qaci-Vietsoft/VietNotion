import { useEffect, useState } from "react";

import { api, type PiiFinding, type Publication } from "../api";

/**
 * Xuất bản trang ra web công khai (NOT-11.3). Máy chủ quét PII trước: có định danh thì dừng lại,
 * cho chủ trang xem chỗ nào rồi mới quyết có xuất bản tiếp không.
 */
export function PublishSection({ page, onChanged }: { page: number; onChanged: (message: string) => void }) {
  const [state, setState] = useState<Publication | null>(null);
  const [findings, setFindings] = useState<PiiFinding[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api
      .publication(page)
      .then((result) => !cancelled && setState(result))
      .catch((reason: Error) => !cancelled && setError(reason.message));
    return () => {
      cancelled = true;
    };
  }, [page]);

  async function publish(allowPii: boolean) {
    setBusy(true);
    setError(null);
    try {
      const result = await api.publish(page, allowPii);
      if (!result.ok) {
        setFindings(result.findings);
        return;
      }
      setFindings(null);
      setState(result.publication);
      onChanged("Đã xuất bản trang ra web công khai.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function unpublish() {
    setBusy(true);
    setError(null);
    try {
      setState(await api.unpublish(page));
      onChanged("Đã gỡ xuất bản; địa chỉ công khai không còn mở được.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }

  const link = state?.published && state.url ? `${window.location.origin}${state.url}` : null;

  return (
    <section aria-label="Xuất bản công khai">
      <h3>Xuất bản ra web</h3>
      {error ? <p className="vn-error">{error}</p> : null}
      {state === null && !error ? <p className="vn-hint">Đang đọc…</p> : null}
      {state && !state.published && !findings ? (
        <>
          <p className="vn-hint">
            Ai có liên kết đều đọc được, không cần đăng nhập. Chỉ chữ của trang này được xuất bản (không kèm ảnh và trang con),
            và VietNotion kiểm tra số căn cước, điện thoại, email… trước khi xuất bản.
          </p>
          <button type="button" disabled={busy} onClick={() => void publish(false)}>
            Xuất bản ra web
          </button>
        </>
      ) : null}
      {findings ? (
        <div role="alert" className="vn-pii-warning">
          <p>
            <strong>Trang có thể chứa thông tin cá nhân.</strong> Xuất bản sẽ đưa chúng ra công khai:
          </p>
          <ul>
            {findings.map((item) => (
              <li key={item.kind}>
                {item.kind} × {item.count} <span className="vn-hint">({item.examples.join(", ")})</span>
              </li>
            ))}
          </ul>
          <p className="vn-hint">Hãy xoá hoặc che các chỗ này rồi xuất bản lại, hoặc xác nhận đây là thông tin được phép công khai.</p>
          <button type="button" disabled={busy} onClick={() => setFindings(null)}>
            Quay lại sửa trang
          </button>{" "}
          <button type="button" disabled={busy} onClick={() => void publish(true)}>
            Vẫn xuất bản
          </button>
        </div>
      ) : null}
      {state?.published && !findings ? (
        <>
          <p>
            Đang công khai{state.pii_acknowledged ? " (đã xác nhận có thông tin cá nhân)" : ""}:
          </p>
          <p>
            <a href={link ?? "#"} target="_blank" rel="noreferrer">
              {link}
            </a>
          </p>
          <p className="vn-hint">Trang công khai là bản chụp lúc xuất bản; sửa trang sau đó chưa lộ ra ngoài cho tới khi bạn cập nhật.</p>
          <button
            type="button"
            onClick={() => {
              if (!link) return;
              void navigator.clipboard?.writeText(link).then(() => setCopied(true));
            }}
          >
            {copied ? "Đã sao chép" : "Sao chép liên kết"}
          </button>{" "}
          <button type="button" disabled={busy} onClick={() => void publish(false)}>
            Cập nhật bản xuất bản
          </button>{" "}
          <button type="button" disabled={busy} onClick={() => void unpublish()}>
            Gỡ xuất bản
          </button>
        </>
      ) : null}
    </section>
  );
}
