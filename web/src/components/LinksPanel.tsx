import { useCallback, useEffect, useState } from "react";

import { api, type LinkTarget, type PageRef } from "../api";
import { Panel } from "./Panel";
import { matchesWords } from "../editor/vietnamese";

/**
 * Liên kết của một trang: trang này trỏ tới đâu, và trang nào trỏ tới đây.
 *
 * Liên kết lưu theo định danh trang nên đổi tiêu đề không làm gãy; tiêu đề hiện ra là tiêu đề
 * hiện hành, đọc lại mỗi lần. Danh sách liên kết ngược do máy chủ lọc theo quyền xem, nên ở
 * đây không lọc thêm lần nữa — lọc hai nơi là cách chắc chắn để hai nơi lệch nhau.
 */
export function LinksPanel({
  page,
  pages,
  onOpen,
  canEdit = true,
}: {
  page: number;
  /** Thêm liên kết là sửa trang; người chỉ xem vẫn thấy và bấm được các liên kết sẵn có. */
  canEdit?: boolean;
  /** Mọi trang trong không gian, để chọn đích khi thêm liên kết. */
  pages: PageRef[];
  onOpen: (page: number) => void;
}) {
  const [outgoing, setOutgoing] = useState<LinkTarget[]>([]);
  const [incoming, setIncoming] = useState<PageRef[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [query, setQuery] = useState("");

  const load = useCallback(() => {
    Promise.all([api.outgoingLinks(page), api.backlinks(page)])
      .then(([links, back]) => {
        setOutgoing(links);
        setIncoming(back);
        setError(null);
      })
      .catch((reason: Error) => setError(reason.message));
  }, [page]);

  useEffect(load, [load]);

  const link = (target: number) => {
    api
      .createLink(page, target)
      .then(() => {
        setAdding(false);
        setQuery("");
        load();
      })
      .catch((reason: Error) => setError(reason.message));
  };

  // Trang đang mở không tự trỏ tới chính nó, và trang đã trỏ rồi thì không trỏ lại.
  const linked = new Set(outgoing.map((item) => item.target_id));
  const candidates = pages.filter(
    (item) =>
      item.id !== page &&
      !linked.has(item.id) &&
      // Không dấu và theo từng từ: "quy trinh" ra "Quy trình", "mau bao cao" ra "Mẫu: Báo cáo tuần".
      matchesWords(query, item.title),
  );

  return (
    <section className="vn-links">
      <div className="vn-links-head">
        <h2>Liên kết</h2>
        {canEdit ? (
          <button type="button" onClick={() => setAdding(true)}>
            Liên kết tới trang…
          </button>
        ) : null}
      </div>
      {error ? <p className="vn-error">{error}</p> : null}
      {/* Chưa có liên kết nào cả hai chiều: một dòng gợi ý thay cho hai cột trống. */}
      {outgoing.length === 0 && incoming.length === 0 ? (
        <p className="vn-hint">Nối trang này với bài liên quan để mở nhanh từ đây.</p>
      ) : (
      <div className="vn-links-grid">
        <div>
          <h3>Trang này trỏ tới</h3>
          {outgoing.length === 0 ? (
            <p className="vn-hint">Chưa có liên kết nào.</p>
          ) : (
            <ul className="vn-links-list">
              {outgoing.map((item) => (
                <li key={item.target_id}>
                  <button
                    type="button"
                    disabled={!item.openable}
                    title={item.deleted ? "Trang đích đang ở thùng rác" : undefined}
                    onClick={() => onOpen(item.target_id)}
                  >
                    {item.title}
                    {item.deleted ? " (đã xóa)" : ""}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
        <div>
          <h3>Trang trỏ tới đây</h3>
          {incoming.length === 0 ? (
            <p className="vn-hint">Chưa trang nào trỏ tới trang này.</p>
          ) : (
            <ul className="vn-links-list">
              {incoming.map((item) => (
                <li key={item.id}>
                  <button type="button" onClick={() => onOpen(item.id)}>
                    {item.title}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
      )}
      {adding ? (
        <Panel title="Liên kết tới trang" onClose={() => setAdding(false)}>
          <input
            className="vn-pick-search"
            placeholder="Lọc theo tên trang"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            autoFocus
          />
          {candidates.length === 0 ? (
            <p className="vn-hint">Không có trang nào khớp.</p>
          ) : (
            <ul className="vn-pick">
              {candidates.map((item) => (
                <li key={item.id}>
                  <button type="button" onClick={() => link(item.id)}>
                    <span className="vn-pick-title">{item.title}</span>
                    <span className="vn-pick-hint">Trỏ tới trang này</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </Panel>
      ) : null}
    </section>
  );
}
