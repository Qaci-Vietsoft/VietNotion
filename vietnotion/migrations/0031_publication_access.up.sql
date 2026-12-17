-- Xuất bản web có mật khẩu và hạn dùng (T10).
-- Mật khẩu chỉ lưu dạng băm argon2id (chuỗi PHC, đã kèm muối), không bao giờ lưu nguyên văn.
-- `expires_at` là thời điểm hết hạn tuyệt đối; để trống nghĩa là không hạn.
-- `failed_attempts` / `locked_until` chống thử mật khẩu liên tục: sai quá số lần cho phép thì khoá
-- một lúc, tính trên từng bản xuất bản (không dựa vào địa chỉ IP vì sau proxy không tin được).
ALTER TABLE page_publications
    ADD COLUMN password_hash text,
    ADD COLUMN expires_at timestamptz,
    ADD COLUMN failed_attempts integer NOT NULL DEFAULT 0,
    ADD COLUMN locked_until timestamptz;
