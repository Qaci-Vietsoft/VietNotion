-- Nhật ký kiểm toán (NOT-20.1): ai xem, sửa, chia sẻ, xuất trang nào và lúc nào.
--
-- Chỉ ghi thêm: trigger chặn sửa và xoá, kể cả với tài khoản ứng dụng, để một người có quyền
-- quản trị không xoá được dấu vết của chính mình. `page_id` không có khoá ngoại và giữ
-- `page_title` lúc xảy ra sự kiện, vì trang có thể bị xoá hẳn sau đó mà nhật ký vẫn phải đọc được.
CREATE TABLE audit_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces,
    page_id bigint,
    page_title text,
    actor_id bigint NOT NULL REFERENCES users,
    action text NOT NULL,
    detail jsonb NOT NULL DEFAULT '{}'::jsonb,
    occurred_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_events_workspace_idx ON audit_events (workspace_id, id DESC);
CREATE INDEX audit_events_page_idx ON audit_events (workspace_id, page_id, id DESC);
CREATE INDEX audit_events_actor_idx ON audit_events (workspace_id, actor_id, id DESC);

CREATE FUNCTION audit_events_append_only() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'nhật ký kiểm toán chỉ được ghi thêm, không sửa hay xoá';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER audit_events_no_change
    BEFORE UPDATE OR DELETE ON audit_events
    FOR EACH ROW EXECUTE FUNCTION audit_events_append_only();
