-- Trợ lý viết / tóm tắt / dịch trong trang: bản xem trước và dấu vết để hoàn tác.
--
-- Chỉ lưu bản xem trước **đã khôi phục** (cùng mức nhạy cảm với nội dung trang mà người
-- yêu cầu vốn đã được xem). Bảng ánh xạ chỗ giữ của lớp che định danh KHÔNG bao giờ được
-- ghi vào đây hay bất kỳ bảng nào khác: nó chỉ sống trong bộ nhớ của phiên.

CREATE TYPE ai_writing_operation AS ENUM ('write', 'summarize', 'translate');
CREATE TYPE ai_suggestion_status AS ENUM ('pending', 'accepted', 'rejected');

CREATE TABLE ai_suggestions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    requested_by bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    operation ai_writing_operation NOT NULL,
    status ai_suggestion_status NOT NULL DEFAULT 'pending',
    -- Phần nội dung thực sự đã được gửi đi, ở dạng đã che, dùng để kiểm toán.
    prompt_sent text NOT NULL,
    preview text NOT NULL,
    source_block_ids bigint[] NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ai_suggestions_page_idx ON ai_suggestions (page_id, id);

CREATE TABLE ai_page_edits (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    suggestion_id bigint NOT NULL UNIQUE REFERENCES ai_suggestions ON DELETE CASCADE,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    inserted_block_ids bigint[] NOT NULL,
    undone boolean NOT NULL DEFAULT false,
    created_by bigint NOT NULL REFERENCES users,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ai_page_edits_page_idx ON ai_page_edits (page_id, id);
