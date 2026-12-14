-- Thứ tự hàng do người dùng đặt (chèn phía trên / phía dưới, kéo đổi chỗ). Số thực để chèn
-- giữa hai hàng không phải đánh số lại cả bảng. Hàng sẵn có giữ đúng thứ tự cũ (theo id).
ALTER TABLE db_rows ADD COLUMN position double precision;
UPDATE db_rows SET position = page_id;
ALTER TABLE db_rows ALTER COLUMN position SET NOT NULL;
CREATE INDEX db_rows_position_idx ON db_rows (table_id, position);
