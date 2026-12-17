-- PostgreSQL không bỏ được giá trị đã thêm vào kiểu enum; giá trị mới ở lại nhưng không cột nào
-- dùng nó sau khi lùi.
UPDATE db_views SET group_by = NULL WHERE group_by IN (SELECT id FROM db_columns WHERE kind::text = 'person');
DELETE FROM db_columns WHERE kind::text = 'person';
