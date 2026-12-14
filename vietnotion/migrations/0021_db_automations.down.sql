ALTER TABLE notifications DROP COLUMN IF EXISTS message;
ALTER TABLE notification_outbox DROP COLUMN IF EXISTS message;
DROP TABLE IF EXISTS db_automations;
