-- Neo nhận xét theo khối, và đánh dấu đã đọc cho thông báo.
--
-- Nhận xét trước đây neo bằng vị trí trong tài liệu cùng sửa (CRDT), mà tài liệu đó chỉ chép từ
-- `page_blocks` một lần rồi không theo các lần sửa qua REST — neo bị tính trên bản cũ. Neo theo id
-- khối thì đúng với mọi đường sửa, vì id khối giữ nguyên khi nội dung khối đổi. Khối bị xoá thì
-- neo về NULL; `anchor_text` vẫn giữ đoạn trích để nhận xét còn đọc được.
ALTER TABLE page_comments
    ADD COLUMN block_id bigint REFERENCES page_blocks (id) ON DELETE SET NULL;

-- Chuông thông báo cần biết cái nào chưa đọc.
ALTER TABLE notifications
    ADD COLUMN read_at timestamptz;

CREATE INDEX notifications_unread_idx ON notifications (recipient_id) WHERE read_at IS NULL;
