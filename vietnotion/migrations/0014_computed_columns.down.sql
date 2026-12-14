-- PostgreSQL không bỏ được giá trị đã thêm vào kiểu enum; các giá trị mới ở lại nhưng không cột nào
-- dùng chúng sau khi lùi.
DELETE FROM db_columns WHERE kind::text IN ('relation', 'rollup', 'formula');
ALTER TABLE db_columns DROP COLUMN IF EXISTS config;
