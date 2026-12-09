-- Khu vực search-data: thùng rác trang, việc nhập chạy nền, và hàng đợi đồng bộ ngoại tuyến.

-- Trang trong thùng rác không còn trong kết quả tìm kiếm thông thường, nhưng vẫn còn bản ghi
-- để khôi phục. Hành động bỏ vào thùng rác thuộc nhóm trang; tầng tìm kiếm chỉ đọc bảng này.
CREATE TABLE page_trash (
    page_id bigint PRIMARY KEY REFERENCES pages ON DELETE CASCADE,
    trashed_by bigint NOT NULL REFERENCES users,
    trashed_at timestamptz NOT NULL DEFAULT now()
);

-- Trạng thái việc nhập nằm trong cơ sở dữ liệu, không nằm trong phiên trình duyệt: đóng
-- trình duyệt giữa chừng thì việc nhập vẫn chạy tiếp và tiến độ vẫn xem lại được.
CREATE TYPE import_status AS ENUM (
    'pending_preview',
    'running',
    'done',
    'failed',
    'cancelled'
);

CREATE TABLE import_jobs (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces,
    parent_page_id bigint REFERENCES pages ON DELETE SET NULL,
    requested_by bigint NOT NULL REFERENCES users,
    source_format text NOT NULL CHECK (source_format IN ('notion', 'word', 'markdown', 'csv')),
    source_name text NOT NULL,
    status import_status NOT NULL,
    -- Tiến độ: số mục đã xử lý trên tổng số mục đếm được của nguồn.
    total_items integer NOT NULL DEFAULT 0,
    done_items integer NOT NULL DEFAULT 0,
    -- Nội dung tệp, giữ lại để chạy tiếp sau khi người dùng xác nhận bản xem trước CSV.
    payload bytea,
    -- Bản xem trước CSV: tên và kiểu đoán được của từng cột, người dùng sửa được trước khi nhập.
    preview jsonb,
    -- Phần không chuyển được: từng mục kèm lý do và vị trí trong nguồn.
    report jsonb NOT NULL DEFAULT '{"skipped": []}'::jsonb,
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX import_jobs_requester_idx ON import_jobs (requested_by, id);

-- Mỗi thay đổi ngoại tuyến mang một mã do máy khách sinh. Khóa chính trên mã đó làm việc
-- gửi lại cùng một hàng đợi (sau khi đóng mở ứng dụng) không ghi nội dung hai lần.
CREATE TABLE offline_changes (
    client_change_id text PRIMARY KEY,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    page_id bigint NOT NULL,
    outcome text NOT NULL CHECK (outcome IN ('applied', 'rejected')),
    reason text,
    synced_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX offline_changes_user_idx ON offline_changes (user_id, synced_at);

-- Trang nào máy khách của một người đã tải về để dùng ngoại tuyến. Lần đồng bộ kế tiếp dùng
-- bảng này để biết bản lưu nào phải xóa khi người đó mất quyền xem.
CREATE TABLE offline_cached_pages (
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    cached_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, page_id)
);
