-- Tài liệu CRDT của trang: trạng thái yrs đã mã hóa (update v1 trọn vẹn).
CREATE TABLE page_crdt_docs (
    page_id bigint PRIMARY KEY REFERENCES pages ON DELETE CASCADE,
    state bytea NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);

-- Nhận xét neo theo vị trí tương đối của CRDT, không theo số thứ tự ký tự.
ALTER TABLE page_comments
    ADD COLUMN anchor_start bytea,
    ADD COLUMN anchor_end bytea,
    ADD COLUMN anchor_text text NOT NULL DEFAULT '',
    ADD COLUMN resolved_at timestamptz,
    ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();

CREATE TABLE page_comment_mentions (
    comment_id bigint NOT NULL REFERENCES page_comments ON DELETE CASCADE,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    PRIMARY KEY (comment_id, user_id)
);

-- Hộp thư đi nằm trong cùng giao dịch với nhận xét: mỗi sự kiện một khóa duy nhất.
CREATE TABLE notification_outbox (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_key text NOT NULL UNIQUE,
    recipient_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    comment_id bigint REFERENCES page_comments ON DELETE CASCADE,
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'sent', 'skipped')),
    attempts integer NOT NULL DEFAULT 0,
    created_at timestamptz NOT NULL DEFAULT now(),
    processed_at timestamptz
);
CREATE INDEX notification_outbox_pending_idx ON notification_outbox (id) WHERE state = 'pending';

-- Thông báo đã gửi. Khóa sự kiện duy nhất chặn gửi trùng kể cả khi tiến trình chạy lại.
CREATE TABLE notifications (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_key text NOT NULL UNIQUE,
    recipient_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    comment_id bigint REFERENCES page_comments ON DELETE CASCADE,
    link text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX notifications_recipient_idx ON notifications (recipient_id, id);

-- Một đợt sửa gom các thay đổi liên tiếp; nghỉ quá lâu thì đóng đợt và chốt phiên bản.
CREATE TABLE page_edit_sessions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    started_at timestamptz NOT NULL DEFAULT now(),
    last_edit_at timestamptz NOT NULL DEFAULT now(),
    closed boolean NOT NULL DEFAULT false
);
CREATE UNIQUE INDEX page_edit_sessions_open_idx ON page_edit_sessions (page_id) WHERE NOT closed;

CREATE TABLE page_edit_session_authors (
    session_id bigint NOT NULL REFERENCES page_edit_sessions ON DELETE CASCADE,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    PRIMARY KEY (session_id, user_id)
);

CREATE TABLE page_versions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    session_id bigint UNIQUE REFERENCES page_edit_sessions ON DELETE SET NULL,
    restored_from bigint REFERENCES page_versions ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX page_versions_page_idx ON page_versions (page_id, id);

-- Khối của một phiên bản. `block_key` giữ danh tính khối qua các phiên bản để
-- phân biệt "chuyển chỗ" với "xóa rồi thêm".
CREATE TABLE page_version_blocks (
    version_id bigint NOT NULL REFERENCES page_versions ON DELETE CASCADE,
    position integer NOT NULL,
    block_key text NOT NULL,
    content text NOT NULL,
    PRIMARY KEY (version_id, position),
    UNIQUE (version_id, block_key)
);

CREATE TABLE page_version_authors (
    version_id bigint NOT NULL REFERENCES page_versions ON DELETE CASCADE,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    PRIMARY KEY (version_id, user_id)
);
