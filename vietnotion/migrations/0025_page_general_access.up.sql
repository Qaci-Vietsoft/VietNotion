-- Quyền chung của một trang (như "General access" của Notion): mọi thành viên không gian đều có
-- vai trò `member_role` trên trang này mà không phải cấp cho từng người. NULL là "chỉ người được
-- mời". Người mới vào không gian tự có quyền chung, không cần ai cấp lại.
ALTER TABLE pages ADD COLUMN member_role page_role;

-- Khách: người vào không gian chỉ nhờ lời mời xem một trang. Khách thấy đúng những trang được
-- cấp riêng, **không bao giờ** nhận quyền chung — kẻo bật "mọi người trong không gian" là lộ
-- cả không gian cho người ngoài.
ALTER TABLE workspace_members DROP CONSTRAINT workspace_members_role_check;
ALTER TABLE workspace_members ADD CONSTRAINT workspace_members_role_check
    CHECK (role IN ('admin', 'member', 'guest'));
ALTER TABLE invitations DROP CONSTRAINT invitations_workspace_role_check;
ALTER TABLE invitations ADD CONSTRAINT invitations_workspace_role_check
    CHECK (workspace_role IN ('admin', 'member', 'guest'));

-- Những người đã vào chỉ nhờ lời mời xem trang (trước khi có vai trò khách) thành khách.
UPDATE workspace_members m SET role = 'guest'
  FROM users u
 WHERE u.id = m.user_id AND m.role = 'member'
   AND EXISTS (SELECT 1 FROM invitations i
                WHERE i.workspace_id = m.workspace_id AND i.page_id IS NOT NULL
                  AND i.status = 'accepted'
                  AND (u.subject = i.subject OR u.subject = 'dev:' || i.subject))
   AND NOT EXISTS (SELECT 1 FROM invitations i
                    WHERE i.workspace_id = m.workspace_id AND i.page_id IS NULL
                      AND i.status = 'accepted'
                      AND (u.subject = i.subject OR u.subject = 'dev:' || i.subject));
UPDATE invitations SET workspace_role = 'guest' WHERE page_id IS NOT NULL AND workspace_role = 'member';

-- Ở mỗi tầng của cây trang, vai trò là vai trò cao hơn giữa quyền cấp riêng cho người đó và
-- quyền chung của trang (khách không tính quyền chung). Vẫn dừng ngay tại tầng gần nhất có quyền (riêng hoặc chung), đúng như
-- trước: trang con đặt quyền chung "Chỉ xem" thì không thừa hưởng "Chỉnh sửa" từ trang cha.
CREATE OR REPLACE FUNCTION effective_role(target bigint, account bigint) RETURNS page_role
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE ancestors AS (
        SELECT p.id, p.parent_id, p.inherit_permissions,
               GREATEST(acl.role, CASE WHEN m.role <> 'guest' THEN p.member_role END) AS role,
               m.role <> 'guest' AS full_member
        FROM pages p
        JOIN workspace_members m ON m.workspace_id = p.workspace_id AND m.user_id = account
        LEFT JOIN page_permissions acl ON acl.page_id = p.id AND acl.user_id = account
        WHERE p.id = target
        UNION
        SELECT p.id, p.parent_id, p.inherit_permissions,
               GREATEST(acl.role, CASE WHEN child.full_member THEN p.member_role END),
               child.full_member
        FROM ancestors child
        JOIN pages p ON p.id = child.parent_id
        LEFT JOIN page_permissions acl ON acl.page_id = p.id AND acl.user_id = account
        WHERE child.inherit_permissions AND child.role IS NULL
    )
    SELECT role FROM ancestors WHERE role IS NOT NULL
$$;
