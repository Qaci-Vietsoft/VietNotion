-- Xuất bản một trang ra web công khai (NOT-11.3). Lưu **bản chụp** HTML tại thời điểm xuất bản,
-- không dựng lại theo trang đang sửa: nội dung đã qua kiểm tra PII chính là nội dung được phục vụ,
-- và sửa trang sau đó không tự lộ ra ngoài cho tới khi chủ trang xuất bản lại.
CREATE TABLE page_publications (
    page_id bigint PRIMARY KEY REFERENCES pages ON DELETE CASCADE,
    -- 64 ký tự hex từ bộ sinh ngẫu nhiên mật mã của PostgreSQL; không đoán được.
    token text NOT NULL UNIQUE DEFAULT replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', ''),
    title text NOT NULL,
    html text NOT NULL,
    published_by bigint NOT NULL REFERENCES users,
    published_at timestamptz NOT NULL DEFAULT now(),
    -- Chủ trang đã xác nhận xuất bản dù kiểm tra PII báo có định danh.
    pii_acknowledged boolean NOT NULL DEFAULT false,
    pii_summary jsonb NOT NULL DEFAULT '[]'::jsonb
);
