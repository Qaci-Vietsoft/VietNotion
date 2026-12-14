-- Lời mời: thêm người vào không gian hay chia sẻ một trang cho người chưa ở trong không gian chỉ
-- có hiệu lực khi người được mời bấm chấp nhận. Người được mời nêu bằng định danh đăng nhập
-- (email viết thường ở bản mạng), nên mời được cả người chưa đăng nhập VietNotion lần nào.
CREATE TABLE invitations (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    -- Có trang: lời mời xem/sửa trang đó (người nhận vào không gian với vai trò thành viên và chỉ
    -- thấy những trang được chia sẻ). Không có trang: lời mời vào không gian.
    page_id bigint REFERENCES pages ON DELETE CASCADE,
    subject text NOT NULL CHECK (length(subject) BETWEEN 1 AND 256),
    workspace_role text NOT NULL DEFAULT 'member' CHECK (workspace_role IN ('admin', 'member')),
    page_role page_role,
    invited_by bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'declined', 'revoked')),
    created_at timestamptz NOT NULL DEFAULT now(),
    decided_at timestamptz,
    CHECK ((page_id IS NULL) = (page_role IS NULL))
);

-- Mỗi người chỉ có một lời mời đang chờ cho cùng một không gian / cùng một trang.
CREATE UNIQUE INDEX invitations_pending_once
    ON invitations (workspace_id, subject, coalesce(page_id, 0)) WHERE status = 'pending';
CREATE INDEX invitations_subject_idx ON invitations (subject) WHERE status = 'pending';
