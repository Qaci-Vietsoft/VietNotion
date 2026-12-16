import { useEffect, useRef, useState } from "react";

import { api, type SearchHit } from "../api";
import { highlight } from "./ChatPanel";

/**
 * Hộp tìm kiếm trên không gian làm việc.
 *
 * Máy chủ lo phần khớp tiếng Việt (gõ không dấu vẫn ra kết quả có dấu) và lọc quyền **trước**
 * khi truy xuất, nên phía giao diện chỉ gửi nguyên chữ người dùng gõ.
 */
export function SearchBox({
  workspace,
  onOpen,
}: {
  workspace: number;
  /** `block` là đoạn khớp nhất: trang mở ra sẽ cuộn tới đó và nháy sáng. */
  onOpen: (page: number, block?: number) => void;
}) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [error, setError] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    window.clearTimeout(timer.current);
    if (query.trim() === "") {
      setHits([]);
      return;
    }
    timer.current = window.setTimeout(() => {
      api
        .search(workspace, query.trim())
        .then((results) => {
          setHits(results);
          setError(null);
        })
        .catch((reason: Error) => setError(reason.message));
    }, 250);
    return () => window.clearTimeout(timer.current);
  }, [query, workspace]);

  return (
    <div className="vn-search">
      <input
        type="search"
        value={query}
        // Chữ gợi ý ngắn cho vừa thanh bên (như bản mẫu VietSoft); tên đầy đủ cho trình đọc màn hình.
        placeholder="Tìm trang"
        aria-label="Tìm trong không gian (gõ không dấu cũng được)"
        title="Gõ không dấu cũng được"
        onChange={(event) => setQuery(event.target.value)}
      />
      {error ? <p className="vn-error">{error}</p> : null}
      {hits.length ? (
        <ul className="vn-search-results">
          {hits.map((hit) => (
            <li key={hit.page_id}>
              <button
                type="button"
                onClick={() => {
                  onOpen(hit.page_id, hit.passage?.block_id);
                  // Đã chọn xong thì đóng danh sách, để nó không che trang vừa mở.
                  setQuery("");
                }}
              >
                <strong>{hit.title}</strong>
                {hit.passage ? (
                  <span className="vn-passage">{highlight({ block_id: hit.passage.block_id, text: hit.passage.text, marks: hit.passage.marks, score: hit.passage.score })}</span>
                ) : hit.excerpt ? (
                  <span>{hit.excerpt}</span>
                ) : null}
              </button>
            </li>
          ))}
        </ul>
      ) : query.trim() !== "" && !error ? (
        <p className="vn-hint">Không có trang nào khớp.</p>
      ) : null}
    </div>
  );
}
