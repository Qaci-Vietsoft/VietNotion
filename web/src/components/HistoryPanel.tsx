import { useEffect, useState } from "react";

import { api, type BlockChange, type PageVersion } from "../api";
import { Panel } from "./Panel";

/**
 * Lịch sử phiên bản của một trang: các đợt sửa, khác biệt theo khối giữa hai đợt, và khôi
 * phục về một đợt cũ.
 *
 * Khôi phục **không** xóa lịch sử: máy chủ tạo một phiên bản mới mang nội dung cũ, nên vẫn
 * quay lại được chỗ vừa rời đi.
 */
function when(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime())
    ? iso
    : date.toLocaleString("vi-VN", { dateStyle: "short", timeStyle: "short" });
}

function changeLine(change: BlockChange): { label: string; text: string } {
  switch (change.kind) {
    case "added":
      return { label: "Thêm", text: change.content };
    case "removed":
      return { label: "Bỏ", text: change.content };
    case "modified":
      return { label: "Sửa", text: `${change.before} → ${change.after}` };
    case "moved":
      return { label: "Chuyển chỗ", text: `${change.content} (${change.from} → ${change.to})` };
  }
}

export function HistoryPanel({
  page,
  canRestore = true,
  onClose,
  onRestored,
}: {
  page: number;
  /** Khôi phục là một lần sửa trang; người chỉ xem vẫn được đọc lịch sử nhưng không khôi phục. */
  canRestore?: boolean;
  onClose: () => void;
  onRestored: (message: string) => void;
}) {
  const [versions, setVersions] = useState<PageVersion[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [from, setFrom] = useState<number | null>(null);
  const [to, setTo] = useState<number | null>(null);
  const [changes, setChanges] = useState<BlockChange[] | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .versions(page)
      .then((list) => {
        if (cancelled) return;
        setVersions(list);
        // So mặc định hai đợt gần nhất: câu hỏi hay gặp nhất là "vừa rồi đổi gì".
        if (list.length >= 2) {
          setFrom(list[list.length - 2].id);
          setTo(list[list.length - 1].id);
        }
      })
      .catch((reason: Error) => !cancelled && setError(reason.message));
    return () => {
      cancelled = true;
    };
  }, [page]);

  useEffect(() => {
    if (from === null || to === null || from === to) {
      setChanges(null);
      return;
    }
    let cancelled = false;
    api
      .compareVersions(page, from, to)
      .then((list) => !cancelled && setChanges(list))
      .catch((reason: Error) => !cancelled && setError(reason.message));
    return () => {
      cancelled = true;
    };
  }, [page, from, to]);

  const restore = (version: number) => {
    api
      .restoreVersion(page, version)
      .then((result) =>
        onRestored(
          `Đã khôi phục về đợt sửa #${result.restored_from}; phiên bản mới là #${result.version}.`,
        ),
      )
      .catch((reason: Error) => setError(reason.message));
  };

  return (
    <Panel title="Lịch sử phiên bản" onClose={onClose} wide>
      {error ? <p className="vn-error">{error}</p> : null}
      {versions === null ? (
        <p className="vn-hint">Đang lấy lịch sử…</p>
      ) : versions.length === 0 ? (
        <p className="vn-hint">
          Trang này chưa có đợt sửa nào được chốt. Sửa trang rồi lưu, lịch sử sẽ có mục đầu
          tiên.
        </p>
      ) : (
        <div className="vn-history">
          <ul className="vn-history-list">
            {versions
              .slice()
              .reverse()
              .map((version) => (
                <li key={version.id}>
                  <div className="vn-history-row">
                    <label>
                      <input
                        type="radio"
                        name="vn-diff-from"
                        checked={from === version.id}
                        onChange={() => setFrom(version.id)}
                      />
                      <span className="vn-sr">Chọn làm bản cũ</span>
                    </label>
                    <label>
                      <input
                        type="radio"
                        name="vn-diff-to"
                        checked={to === version.id}
                        onChange={() => setTo(version.id)}
                      />
                      <span className="vn-sr">Chọn làm bản mới</span>
                    </label>
                    <span className="vn-history-when">
                      #{version.id} · {when(version.created_at)}
                    </span>
                    <span className="vn-history-meta">
                      {version.blocks.length} khối
                      {version.restored_from
                        ? ` · khôi phục từ #${version.restored_from}`
                        : ""}
                    </span>
                    {canRestore ? (
                      <button type="button" onClick={() => restore(version.id)}>
                        Khôi phục
                      </button>
                    ) : null}
                  </div>
                </li>
              ))}
          </ul>
          <div className="vn-history-diff">
            <h3>
              Khác biệt
              {from !== null && to !== null ? ` giữa #${from} và #${to}` : ""}
            </h3>
            {from === null || to === null || from === to ? (
              <p className="vn-hint">
                Chọn một bản cũ (cột trái) và một bản mới (cột phải) để xem khác biệt.
              </p>
            ) : changes === null ? (
              <p className="vn-hint">Đang so…</p>
            ) : changes.length === 0 ? (
              <p className="vn-hint">Hai đợt này giống nhau.</p>
            ) : (
              <ul className="vn-diff">
                {changes.map((change, index) => {
                  const line = changeLine(change);
                  return (
                    <li key={`${change.block_key}-${index}`} data-kind={change.kind}>
                      <span className="vn-diff-kind">{line.label}</span>
                      <span className="vn-diff-text">{line.text}</span>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        </div>
      )}
    </Panel>
  );
}
