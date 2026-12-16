-- Bản chụp đầy đủ của trang ở mỗi phiên bản: từng khối với kiểu, thuộc tính, cha con và vị trí,
-- đúng như `page_blocks`. Trước đây phiên bản chỉ giữ chữ của từng khối (`page_version_blocks`)
-- nên khôi phục không dựng lại được trang mà trình soạn thảo đọc (tiêu đề thành đoạn thường,
-- bảng, ảnh, công thức mất). Phiên bản cũ không có cột này thì khôi phục theo chữ như trước.
ALTER TABLE page_versions ADD COLUMN blocks_json jsonb;
