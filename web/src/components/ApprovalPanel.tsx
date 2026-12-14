import { useCallback, useEffect, useState } from "react";

import { api, type ApprovalState, type WorkspaceMember } from "../api";
import { Panel } from "./Panel";

/**
 * Duyệt tài liệu (NOT-21.1). Người sửa được trang gửi duyệt cho một người khác; người duyệt đồng ý
 * hoặc trả lại kèm lý do. Người duyệt chỉ đồng ý được đúng bản họ đang đọc: nếu trang bị sửa giữa
 * chừng, máy chủ từ chối và màn hình nạp lại bản mới để họ đọc lại.
 */

const STATUS_LABEL = { pending: "đang chờ duyệt", approved: "đã duyệt", returned: "bị trả lại", cancelled: "đã rút lại" } as const;
const name = (subject: string) => (subject.startsWith("dev:") ? subject.slice(4) : subject);

export function ApprovalPanel({
  page,
  workspace,
  canEdit,
  onClose,
  onChanged,
}: {
  page: number;
  workspace: number;
  canEdit: boolean;
  onClose: () => void;
  onChanged: () => void;
}) {
  const [state, setState] = useState<ApprovalState | null>(null);
  const [members, setMembers] = useState<WorkspaceMember[]>([]);
  const [me, setMe] = useState<number | null>(null);
  const [reviewer, setReviewer] = useState<number | null>(null);
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    () =>
      api
        .approval(page)
        .then(setState)
        .catch((failure: Error) => setError(failure.message)),
    [page],
  );

  useEffect(() => {
    void load();
    api.me().then((user) => setMe(user.id)).catch(() => undefined);
    api.members(workspace).then(setMembers).catch(() => undefined);
  }, [load, workspace]);

  async function run(work: () => Promise<unknown>, done: string) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await work();
      setNotice(done);
      setReason("");
      await load();
      onChanged();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  async function decide(decision: "approve" | "return") {
    if (!state) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const result = await api.decideApproval(page, decision, reason, state.signature);
      if (!result.ok) {
        await load();
        setError("Trang vừa được sửa sau khi bạn mở. Đã nạp lại bản mới — hãy đọc lại rồi quyết định.");
        return;
      }
      setNotice(decision === "approve" ? "Đã đồng ý." : "Đã trả lại kèm lý do.");
      setReason("");
      await load();
      onChanged();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  const current = state?.current ?? null;
  const iAmReviewer = current !== null && me !== null && current.reviewer === me;
  const others = members.filter((member) => member.id !== me);

  return (
    <Panel title="Duyệt tài liệu" onClose={onClose} wide>
      {error ? <p className="vn-error">{error}</p> : null}
      {notice ? <p className="vn-notice" role="status">{notice}</p> : null}
      {state === null && !error ? <p className="vn-hint">Đang đọc…</p> : null}

      {state ? (
        <>
          {state.approved_and_unchanged ? (
            <p role="status">✔ Nội dung hiện tại là bản <strong>đã được duyệt</strong>.</p>
          ) : null}

          {current ? (
            <section aria-label="Yêu cầu đang chờ">
              <p>
                <strong>{current.requested_by_name}</strong> đã gửi duyệt cho <strong>{current.reviewer_name}</strong> — đang chờ duyệt.
              </p>
              {iAmReviewer ? (
                <>
                  <p className="vn-hint">Hãy đọc trang rồi quyết định. Trả lại cần ghi lý do.</p>
                  <textarea
                    aria-label="Lý do trả lại"
                    placeholder="Lý do (bắt buộc khi trả lại)"
                    value={reason}
                    onChange={(event) => setReason(event.target.value)}
                    rows={3}
                  />
                  <div>
                    <button type="button" disabled={busy} onClick={() => void decide("approve")}>
                      Đồng ý
                    </button>{" "}
                    <button type="button" disabled={busy || !reason.trim()} onClick={() => void decide("return")}>
                      Trả lại
                    </button>
                  </div>
                </>
              ) : null}
              {canEdit && !iAmReviewer ? (
                <button type="button" disabled={busy} onClick={() => void run(() => api.cancelApproval(page), "Đã rút yêu cầu.")}>
                  Rút yêu cầu
                </button>
              ) : null}
            </section>
          ) : canEdit ? (
            <section aria-label="Gửi duyệt">
              <p className="vn-hint">Chọn người duyệt (họ phải xem được trang này).</p>
              <select aria-label="Người duyệt" value={reviewer ?? ""} onChange={(event) => setReviewer(Number(event.target.value) || null)}>
                <option value="">Chọn người duyệt…</option>
                {others.map((member) => (
                  <option key={member.id} value={member.id}>
                    {name(member.subject)}
                  </option>
                ))}
              </select>{" "}
              <button
                type="button"
                disabled={busy || reviewer === null}
                onClick={() => reviewer !== null && void run(() => api.submitApproval(page, reviewer), "Đã gửi duyệt.")}
              >
                Gửi duyệt
              </button>
            </section>
          ) : (
            <p className="vn-hint">Trang này không có yêu cầu duyệt nào đang chờ.</p>
          )}

          {state.history.length ? (
            <section aria-label="Lịch sử duyệt">
              <h3>Lịch sử</h3>
              <ul>
                {state.history.map((item) => (
                  <li key={item.id}>
                    {new Date(item.requested_at).toLocaleString("vi-VN")} — {item.requested_by_name} → {item.reviewer_name}:{" "}
                    <strong>{STATUS_LABEL[item.status]}</strong>
                    {item.reason ? <span className="vn-hint"> — “{item.reason}”</span> : null}
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
        </>
      ) : null}
    </Panel>
  );
}
