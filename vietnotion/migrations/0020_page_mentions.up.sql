-- Nhắc tên ngay trong nội dung trang (gõ @): người nhắc được ghi lại để thông báo nói đúng "ai nhắc bạn",
-- kể cả khi không có nhận xét nào đi kèm.
ALTER TABLE notification_outbox ADD COLUMN actor_id bigint REFERENCES users ON DELETE SET NULL;
ALTER TABLE notifications ADD COLUMN actor_id bigint REFERENCES users ON DELETE SET NULL;
