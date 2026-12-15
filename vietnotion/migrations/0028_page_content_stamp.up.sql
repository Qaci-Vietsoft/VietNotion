-- `pages.updated_at` đổi mỗi khi nội dung trang đổi — khối, ô của hàng bảng dữ liệu, tên, thùng
-- rác, mẫu. Chỉ mục tìm kiếm (giữ trong bộ nhớ) so dấu này để biết phải dựng lại, thay vì chờ
-- tới 60 giây: vừa sửa xong là tìm thấy, Copilot đọc đúng bản mới.
CREATE FUNCTION touch_pages_from_blocks() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE pages SET updated_at = now() WHERE id IN (SELECT DISTINCT page_id FROM changed);
    RETURN NULL;
END
$$;
CREATE TRIGGER page_blocks_touch_insert AFTER INSERT ON page_blocks
    REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION touch_pages_from_blocks();
CREATE TRIGGER page_blocks_touch_update AFTER UPDATE ON page_blocks
    REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION touch_pages_from_blocks();
CREATE TRIGGER page_blocks_touch_delete AFTER DELETE ON page_blocks
    REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION touch_pages_from_blocks();

CREATE FUNCTION touch_pages_from_cells() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE pages SET updated_at = now() WHERE id IN (SELECT DISTINCT row_id FROM changed);
    RETURN NULL;
END
$$;
CREATE TRIGGER db_cells_touch_insert AFTER INSERT ON db_cells
    REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION touch_pages_from_cells();
CREATE TRIGGER db_cells_touch_update AFTER UPDATE ON db_cells
    REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION touch_pages_from_cells();
CREATE TRIGGER db_cells_touch_delete AFTER DELETE ON db_cells
    REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION touch_pages_from_cells();

CREATE FUNCTION touch_page_itself() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.title IS DISTINCT FROM OLD.title OR NEW.deleted_at IS DISTINCT FROM OLD.deleted_at
       OR NEW.is_template IS DISTINCT FROM OLD.is_template THEN
        NEW.updated_at := now();
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER pages_touch BEFORE UPDATE ON pages FOR EACH ROW EXECUTE FUNCTION touch_page_itself();
