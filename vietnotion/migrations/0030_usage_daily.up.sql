-- Thống kê sử dụng: mỗi ngày (giờ Việt Nam), mỗi người, mỗi tính năng một dòng kèm số lần.
-- Không lưu nội dung, email hay địa chỉ IP. Xoá tài khoản thì các dòng xoá theo.
CREATE TABLE usage_daily (
    day date NOT NULL,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    feature text NOT NULL,
    count integer NOT NULL DEFAULT 1 CHECK (count > 0),
    PRIMARY KEY (day, user_id, feature)
);
CREATE INDEX usage_daily_user_idx ON usage_daily (user_id, day);
