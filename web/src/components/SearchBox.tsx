import { useEffect, useRef, useState } from "react";

import { api, type SearchHit } from "../api";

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
  onOpen: (page: number) => void;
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
        placeholder="Tìm trong không gian (gõ không dấu cũng được)"
        onChange={(event) => setQuery(event.target.value)}
      />
      {error ? <p className="vn-error">{error}</p> : null}
      {hits.length ? (
        <ul className="vn-search-results">
          {hits.map((hit) => (
            <li key={hit.page_id}>
              <button type="button" onClick={() => onOpen(hit.page_id)}>
                <strong>{hit.title}</strong>
                {hit.excerpt ? <span>{hit.excerpt}</span> : null}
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
