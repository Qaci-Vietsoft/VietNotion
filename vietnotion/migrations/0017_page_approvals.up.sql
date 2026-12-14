-- Quy trình phê duyệt tài liệu (NOT-21.1): gửi duyệt, người duyệt đồng ý hoặc trả lại kèm lý do.
--
-- `*_signature` là mã băm nội dung trang (tiêu đề + mọi khối). Người duyệt chỉ đồng ý được đúng bản
-- họ đã xem: nếu trang bị sửa sau khi họ mở, quyết định bị từ chối và họ phải đọc lại.
CREATE TABLE page_approvals (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    requested_by bigint NOT NULL REFERENCES users,
    reviewer_id bigint NOT NULL REFERENCES users,
    status text NOT NULL CHECK (status IN ('pending', 'approved', 'returned', 'cancelled')),
    reason text,
    requested_at timestamptz NOT NULL DEFAULT now(),
    decided_at timestamptz,
    requested_signature text NOT NULL,
    decided_signature text,
    CHECK (requested_by <> reviewer_id)
);
-- Mỗi trang chỉ có một yêu cầu đang chờ.
CREATE UNIQUE INDEX page_approvals_one_pending ON page_approvals (page_id) WHERE status = 'pending';
CREATE INDEX page_approvals_reviewer_idx ON page_approvals (reviewer_id, status);
CREATE INDEX page_approvals_page_idx ON page_approvals (page_id, id DESC);
