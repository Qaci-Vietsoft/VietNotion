-- API cho tích hợp ngoài (NOT-18.1): token cá nhân, webhook của không gian.

-- Token cá nhân. Chỉ lưu **mã băm** SHA-256: lộ cơ sở dữ liệu không lộ token dùng được. Token hành
-- động đúng bằng quyền của chủ nó (mọi kiểm quyền vẫn đi qua `effective_role`), nên `scope`
-- chỉ thu hẹp thêm: `read` không ghi được gì.
CREATE TABLE api_tokens (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    name text NOT NULL,
    token_hash text NOT NULL UNIQUE,
    -- 8 ký tự đầu của token, để người dùng nhận ra token nào trong danh sách.
    prefix text NOT NULL,
    scope text NOT NULL CHECK (scope IN ('read', 'write')),
    created_at timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    revoked_at timestamptz
);
CREATE INDEX api_tokens_user_idx ON api_tokens (user_id) WHERE revoked_at IS NULL;

-- Webhook của không gian: khi có sự kiện (cùng tên với nhật ký kiểm toán) thì gửi một yêu cầu POST
-- tới `url`, ký bằng HMAC-SHA256 với `secret`. Gói tin chỉ chứa siêu dữ liệu, không có nội dung trang.
CREATE TABLE webhooks (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    url text NOT NULL,
    secret text NOT NULL,
    -- Rỗng nghĩa là mọi sự kiện.
    events text[] NOT NULL DEFAULT '{}',
    active boolean NOT NULL DEFAULT true,
    created_by bigint NOT NULL REFERENCES users,
    created_at timestamptz NOT NULL DEFAULT now(),
    last_status integer,
    last_error text,
    last_delivery_at timestamptz,
    consecutive_failures integer NOT NULL DEFAULT 0
);
CREATE INDEX webhooks_workspace_idx ON webhooks (workspace_id) WHERE active;
