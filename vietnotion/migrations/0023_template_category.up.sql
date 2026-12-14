-- Nhóm của một mẫu (Công việc, Dự án, Học tập…) để thư viện mẫu lọc theo nhóm. Mẫu người dùng tự đánh
-- dấu không có nhóm (NULL) và hiện ở nhóm "Của tôi".
ALTER TABLE pages ADD COLUMN template_category text;
