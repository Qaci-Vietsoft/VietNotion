-- Ba dạng xem mới của bảng dữ liệu: lịch, thư viện (thẻ) và dòng thời gian.
-- Lịch và dòng thời gian đặt hàng theo một cột ngày; dòng thời gian có thể thêm cột ngày kết thúc.
ALTER TABLE db_views DROP CONSTRAINT IF EXISTS db_views_kind_check;
ALTER TABLE db_views ADD CONSTRAINT db_views_kind_check
    CHECK (kind IN ('table', 'kanban', 'list', 'calendar', 'gallery', 'timeline'));
ALTER TABLE db_views ADD COLUMN date_column bigint REFERENCES db_columns ON DELETE SET NULL;
ALTER TABLE db_views ADD COLUMN end_column bigint REFERENCES db_columns ON DELETE SET NULL;
