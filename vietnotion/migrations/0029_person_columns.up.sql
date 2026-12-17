-- Cột Người (người phụ trách) của bảng dữ liệu: ô lưu mảng mã người dùng trong `db_cells`
-- như cột quan hệ; lọc "là tôi", nhóm kanban theo người và thông báo khi được giao đều dựa trên đó.
ALTER TYPE db_column_kind ADD VALUE IF NOT EXISTS 'person';
