import { useCallback, useEffect, useState } from "react";

import { api, type Backup } from "../api";
import { Panel } from "./Panel";

/**
 * Sao lưu và phục hồi cả không gian (NOT-20.3). Mỗi bản là một mốc thời gian. Phục hồi dựng bản sao
 * lưu thành một trang mới ở cấp ngoài cùng và không ghi đè gì đang có.
 */

const size = (bytes: number) => (bytes >= 1_048_576 ? `${(bytes / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`);

export function BackupPanel({
  workspace,
  workspaceName,
  onRestored,
  onClose,
}: {
  workspace: number;
  workspaceName: string;
  /** Phục hồi xong: cây trang phải đọc lại, rồi mở trang gốc mới. */
  onRestored: (rootPage: number) => void;
  onClose: () => void;
}) {
  const [backups, setBackups] = useState<Backup[] | null>(null);
  const [limit, setLimit] = useState(20);
  const [label, setLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(
    () =>
      api
        .backups(workspace)
        .then((result) => {
          setBackups(result.backups);
          setLimit(result.limit);
        })
        .catch((failure: Error) => setError(failure.message)),
    [workspace],
  );

  useEffect(() => {
    void load();
  }, [load]);

  async function run(work: () => Promise<unknown>, done?: string) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await work();
      if (done) setNotice(done);
      await load();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  async function restore(backup: Backup) {
    const when = new Date(backup.created_at).toLocaleString("vi-VN");
    if (!window.confirm(`Phục hồi bản sao lưu lúc ${when}?\n\nTrang đang có không bị đổi; bản sao lưu được dựng thành một trang mới ở cấp ngoài cùng.`)) return;
    setBusy(true);
    setError(null);
    try {
      const result = await api.restoreBackup(workspace, backup.id);
      onRestored(result.root_page);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
      setBusy(false);
    }
  }

  async function download(backup: Backup) {
    await run(async () => {
      const blob = await api.downloadBackup(workspace, backup.id);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = `sao-luu-${backup.id}.json`;
      link.click();
      URL.revokeObjectURL(link.href);
    });
  }

  return (
    <Panel title={`Sao lưu — ${workspaceName}`} onClose={onClose} wide>
      <p className="vn-hint">
        Mỗi bản sao lưu chụp cây trang, nội dung và bảng dữ liệu của không gian tại một thời điểm. Chưa gồm tệp đính kèm, nhận xét và quyền riêng
        từng trang.
      </p>
      {error ? <p className="vn-error">{error}</p> : null}
      {notice ? <p className="vn-notice" role="status">{notice}</p> : null}
      <form
        className="vn-audit-bar"
        onSubmit={(event) => {
          event.preventDefault();
          void run(() => api.createBackup(workspace, label.trim()).then(() => setLabel("")), "Đã tạo bản sao lưu.");
        }}
      >
        <input aria-label="Tên bản sao lưu" placeholder="Tên (không bắt buộc), ví dụ: trước khi dọn dẹp" value={label} onChange={(e) => setLabel(e.target.value)} />
        <button type="submit" disabled={busy || (backups?.length ?? 0) >= limit}>
          Tạo bản sao lưu
        </button>
      </form>
      {backups === null && !error ? <p className="vn-hint">Đang tải…</p> : null}
      {backups && backups.length === 0 ? <p className="vn-hint">Chưa có bản sao lưu nào.</p> : null}
      {backups && backups.length ? (
        <table className="vn-audit-table">
          <thead>
            <tr>
              <th scope="col">Mốc thời gian</th>
              <th scope="col">Tên</th>
              <th scope="col">Nội dung</th>
              <th scope="col" />
            </tr>
          </thead>
          <tbody>
            {backups.map((backup) => (
              <tr key={backup.id}>
                <td>{new Date(backup.created_at).toLocaleString("vi-VN")}</td>
                <td>{backup.label || <span className="vn-hint">—</span>}</td>
                <td>
                  {backup.page_count} trang · {size(backup.size_bytes)}
                  {backup.created_by ? <span className="vn-hint"> · {backup.created_by}</span> : null}
                </td>
                <td>
                  <button type="button" disabled={busy} onClick={() => void restore(backup)}>
                    Phục hồi
                  </button>{" "}
                  <button type="button" disabled={busy} onClick={() => void download(backup)}>
                    Tải về
                  </button>{" "}
                  <button
                    type="button"
                    disabled={busy}
                    aria-label={`Xoá bản sao lưu ${backup.id}`}
                    onClick={() => {
                      if (window.confirm("Xoá bản sao lưu này? Không khôi phục lại được.")) void run(() => api.deleteBackup(workspace, backup.id), "Đã xoá bản sao lưu.");
                    }}
                  >
                    Xoá
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}
      <p className="vn-hint">Tối đa {limit} bản; xoá bản cũ để tạo bản mới khi đầy.</p>
    </Panel>
  );
}
