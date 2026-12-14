-- Cột quan hệ (liên kết hàng của một bảng khác), cột tổng hợp (gom giá trị qua quan hệ) và
-- cột công thức. Quan hệ lưu trong `db_cells` như mọi ô (mảng mã hàng); tổng hợp và công thức
-- không lưu gì, tính lúc đọc. `config` giữ phần cấu hình riêng của từng loại.
ALTER TYPE db_column_kind ADD VALUE IF NOT EXISTS 'relation';
ALTER TYPE db_column_kind ADD VALUE IF NOT EXISTS 'rollup';
ALTER TYPE db_column_kind ADD VALUE IF NOT EXISTS 'formula';
ALTER TABLE db_columns ADD COLUMN config jsonb NOT NULL DEFAULT '{}'::jsonb;
