DELETE FROM db_views WHERE kind IN ('calendar', 'gallery', 'timeline');
ALTER TABLE db_views DROP COLUMN IF EXISTS end_column;
ALTER TABLE db_views DROP COLUMN IF EXISTS date_column;
ALTER TABLE db_views DROP CONSTRAINT IF EXISTS db_views_kind_check;
ALTER TABLE db_views ADD CONSTRAINT db_views_kind_check CHECK (kind IN ('table', 'kanban', 'list'));
