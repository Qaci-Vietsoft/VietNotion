CREATE OR REPLACE FUNCTION effective_role(target bigint, account bigint) RETURNS page_role
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE ancestors AS (
        SELECT p.id, p.parent_id, p.inherit_permissions, acl.role
        FROM pages p
        JOIN workspace_members m ON m.workspace_id = p.workspace_id AND m.user_id = account
        LEFT JOIN page_permissions acl ON acl.page_id = p.id AND acl.user_id = account
        WHERE p.id = target
        UNION
        SELECT p.id, p.parent_id, p.inherit_permissions, acl.role
        FROM ancestors child
        JOIN pages p ON p.id = child.parent_id
        LEFT JOIN page_permissions acl ON acl.page_id = p.id AND acl.user_id = account
        WHERE child.inherit_permissions AND child.role IS NULL
    )
    SELECT role FROM ancestors WHERE role IS NOT NULL
$$;
ALTER TABLE pages DROP COLUMN IF EXISTS member_role;
UPDATE invitations SET workspace_role = 'member' WHERE workspace_role = 'guest';
UPDATE workspace_members SET role = 'member' WHERE role = 'guest';
ALTER TABLE invitations DROP CONSTRAINT invitations_workspace_role_check;
ALTER TABLE invitations ADD CONSTRAINT invitations_workspace_role_check
    CHECK (workspace_role IN ('admin', 'member'));
ALTER TABLE workspace_members DROP CONSTRAINT workspace_members_role_check;
ALTER TABLE workspace_members ADD CONSTRAINT workspace_members_role_check
    CHECK (role IN ('admin', 'member'));
