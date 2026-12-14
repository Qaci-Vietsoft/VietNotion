ALTER TABLE notifications DROP COLUMN IF EXISTS actor_id;
ALTER TABLE notification_outbox DROP COLUMN IF EXISTS actor_id;
