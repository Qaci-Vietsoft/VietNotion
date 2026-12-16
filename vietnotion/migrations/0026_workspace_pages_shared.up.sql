-- Không gian là chỗ làm việc chung: trang ở cấp ngoài cùng mặc định mở cho mọi thành viên (quyền
-- "Chỉnh sửa", như teamspace của Notion). Trước đây trang mới chỉ người tạo xem được, nên người
-- được mời vào không gian gần như không thấy gì. Trang riêng tư là lựa chọn rõ ràng: tạo ở mục
-- "Riêng tư" (máy chủ tắt quyền chung ngay sau khi tạo) hoặc đổi trong hộp Chia sẻ. Khách không
-- bao giờ nhận quyền chung (`effective_role`, 0025).
--
-- Đặt mặc định ở đây, không ở từng đường tạo trang, để mọi đường (trang mới, mẫu, nhập tệp, sao
-- lưu, cắt web…) đều theo cùng một luật. Trang con không bị đụng: nó thừa hưởng từ trang cha.
CREATE FUNCTION default_workspace_access() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.member_role := 'editor';
    RETURN NEW;
END
$$;
CREATE TRIGGER root_page_shared_with_workspace BEFORE INSERT ON pages
    FOR EACH ROW WHEN (NEW.parent_id IS NULL AND NEW.member_role IS NULL)
    EXECUTE FUNCTION default_workspace_access();

-- Trang ngoài cùng đã có: mở cho cả không gian (quyết định của người dùng ngày 15/12/2026). Trang
-- con đã đặt quyền riêng vẫn giữ hạn chế vì nó không thừa hưởng.
UPDATE pages SET member_role = 'editor' WHERE parent_id IS NULL AND member_role IS NULL;
