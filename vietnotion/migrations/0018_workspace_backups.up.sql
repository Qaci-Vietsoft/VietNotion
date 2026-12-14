-- Sao lưu và phục hồi cả không gian (NOT-20.3): mỗi bản sao lưu là một mốc thời gian, chứa cây trang,
-- khối và bảng dữ liệu (cột, chế độ xem, hàng, ô) của không gian lúc đó.
CREATE TABLE workspace_backups (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    created_by bigint NOT NULL REFERENCES users,
    label text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    page_count integer NOT NULL,
    size_bytes bigint NOT NULL,
    data jsonb NOT NULL
);
CREATE INDEX workspace_backups_workspace_idx ON workspace_backups (workspace_id, id DESC);
