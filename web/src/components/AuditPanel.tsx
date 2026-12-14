import { useEffect, useState } from "react";

import { api, type AuditEvent } from "../api";
import { Panel } from "./Panel";

/**
 * Nhật ký kiểm toán (NOT-20.1): ai xem, sửa, chia sẻ, xuất trang nào và lúc nào.
 * Chỉ quản trị viên của không gian mở được; máy chủ quyết quyền, giao diện chỉ ẩn nút với người khác.
 */

export const ACTION_LABEL: Record<string, string> = {
  view: "xem",
  edit: "sửa",
  rename: "đổi tên",
  create: "tạo",
  import: "nhập tệp vào",
  move: "chuyển",
  trash: "bỏ vào thùng rác",
  restore: "khôi phục",
  purge: "xoá hẳn",
  comment: "nhận xét",
  share: "đổi quyền chia sẻ",
  member: "đổi thành viên không gian",
  export: "xuất",
};

const FILTERS = ["", "view", "edit", "share", "export", "trash", "create"];

function describe(event: AuditEvent): string {
  const detail = event.detail ?? {};
  if (event.action === "share") return detail.change === "revoke" ? "thu hồi quyền" : detail.change === "grant" ? "cấp quyền" : "đổi kế thừa quyền";
  if (event.action === "member") return detail.change === "remove" ? "mời một thành viên ra" : "thêm một thành viên";
  if (event.action === "export") return detail.scope === "workspace" ? "xuất toàn bộ không gian" : `xuất (${String(detail.format ?? "")})`;
  return ACTION_LABEL[event.action] ?? event.action;
}

export function AuditPanel({
  workspace,
  workspaceName,
  onOpen,
  onClose,
}: {
  workspace: number;
  workspaceName: string;
  onOpen: (page: number) => void;
  onClose: () => void;
}) {
  const [events, setEvents] = useState<AuditEvent[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const [action, setAction] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setEvents(null);
    setError(null);
    api
      .audit(workspace, { action: action || undefined })
      .then((result) => {
        if (cancelled) return;
        setEvents(result.events);
        setNext(result.next_before);
      })
      .catch((failure: Error) => !cancelled && setError(failure.message));
    return () => {
      cancelled = true;
    };
  }, [workspace, action]);

  async function more() {
    if (next === null) return;
    setBusy(true);
    try {
      const result = await api.audit(workspace, { action: action || undefined, before: next });
      setEvents((now) => [...(now ?? []), ...result.events]);
      setNext(result.next_before);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  async function download() {
    setBusy(true);
    try {
      const blob = await api.auditCsv(workspace);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = "nhat-ky-kiem-toan.csv";
      link.click();
      URL.revokeObjectURL(link.href);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Panel title={`Nhật ký kiểm toán — ${workspaceName}`} onClose={onClose} wide>
      <div className="vn-audit-bar">
        <label>
          Hành động{" "}
          <select aria-label="Lọc theo hành động" value={action} onChange={(event) => setAction(event.target.value)}>
            {FILTERS.map((value) => (
              <option key={value} value={value}>
                {value ? ACTION_LABEL[value] : "Tất cả"}
              </option>
            ))}
          </select>
        </label>
        <span className="vn-spacer" />
        <button type="button" onClick={() => void download()} disabled={busy}>
          Tải CSV
        </button>
      </div>
      {error ? <p className="vn-error">{error}</p> : null}
      {events === null && !error ? <p className="vn-hint">Đang tải…</p> : null}
      {events && events.length === 0 ? <p className="vn-hint">Chưa có sự kiện nào.</p> : null}
      {events && events.length ? (
        <table className="vn-audit-table">
          <thead>
            <tr>
              <th scope="col">Lúc</th>
              <th scope="col">Ai</th>
              <th scope="col">Làm gì</th>
              <th scope="col">Trang</th>
            </tr>
          </thead>
          <tbody>
            {events.map((event) => (
              <tr key={event.id}>
                <td>{new Date(event.at).toLocaleString("vi-VN")}</td>
                <td>{event.actor}</td>
                <td>{describe(event)}</td>
                <td>
                  {event.page_id !== null ? (
                    <button type="button" className="vn-audit-page" onClick={() => onOpen(event.page_id!)}>
                      {event.page_title || "Không tên"}
                    </button>
                  ) : (
                    <span className="vn-hint">—</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}
      {next !== null ? (
        <button type="button" onClick={() => void more()} disabled={busy}>
          Xem thêm
        </button>
      ) : null}
    </Panel>
  );
}
