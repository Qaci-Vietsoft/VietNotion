-- Tự động hóa của bảng dữ liệu (NOT-07.3): "khi hàng đổi trạng thái thì giao việc, gửi thông báo".
-- Luật chạy trong chính giao dịch ghi hàng, nên hoặc hàng và hệ quả của nó cùng được ghi, hoặc không gì cả.
CREATE TABLE db_automations (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_id bigint NOT NULL REFERENCES db_tables ON DELETE CASCADE,
    name text NOT NULL,
    enabled boolean NOT NULL DEFAULT true,
    trigger jsonb NOT NULL,
    actions jsonb NOT NULL,
    created_by bigint NOT NULL REFERENCES users,
    created_at timestamptz NOT NULL DEFAULT now(),
    last_run_at timestamptz,
    run_count integer NOT NULL DEFAULT 0,
    last_error text
);
CREATE INDEX db_automations_table_idx ON db_automations (table_id) WHERE enabled;

-- Thông báo của luật tự động mang lời nhắn riêng ("Việc X đã chuyển sang Xong").
ALTER TABLE notification_outbox ADD COLUMN message text;
ALTER TABLE notifications ADD COLUMN message text;
