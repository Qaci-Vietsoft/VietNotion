CREATE TABLE users (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    subject text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    token uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    expires_at timestamptz NOT NULL DEFAULT (now() + interval '1 day')
);

CREATE TABLE workspaces (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE workspace_members (
    workspace_id bigint NOT NULL REFERENCES workspaces ON DELETE CASCADE,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN ('admin', 'member')),
    PRIMARY KEY (workspace_id, user_id)
);

CREATE TABLE permission_audit_logs (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces,
    page_id bigint NOT NULL,
    previous_owner_id bigint NOT NULL REFERENCES users,
    actor_id bigint NOT NULL REFERENCES users,
    new_owner_id bigint NOT NULL REFERENCES users,
    occurred_at timestamptz NOT NULL DEFAULT now()
);


CREATE TYPE page_role AS ENUM ('viewer', 'commenter', 'editor', 'owner');

CREATE TABLE pages (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    workspace_id bigint NOT NULL REFERENCES workspaces,
    parent_id bigint,
    title text NOT NULL,
    inherit_permissions boolean NOT NULL DEFAULT true,
    created_by bigint NOT NULL REFERENCES users,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, id),
    FOREIGN KEY (workspace_id, parent_id) REFERENCES pages (workspace_id, id),
    CHECK (parent_id IS DISTINCT FROM id)
);
CREATE INDEX pages_parent_idx ON pages (workspace_id, parent_id);

CREATE TABLE page_permissions (
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    user_id bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    role page_role NOT NULL,
    PRIMARY KEY (page_id, user_id)
);

-- Quyền chủ của trang gốc hoặc trang đặt riêng cũng là một bản ghi cấp quyền.
CREATE FUNCTION grant_initial_owner() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO page_permissions VALUES (NEW.id, NEW.created_by, 'owner');
    RETURN NEW;
END
$$;
CREATE TRIGGER initial_page_owner AFTER INSERT ON pages
    FOR EACH ROW WHEN (NEW.parent_id IS NULL OR NOT NEW.inherit_permissions)
    EXECUTE FUNCTION grant_initial_owner();

-- UNION loại các bước lặp nếu cây chứa chu trình. Dừng ngay tại quyền gần nhất,
-- kể cả khi quyền đó thấp hơn quyền được cấp ở phía trên.
CREATE FUNCTION effective_role(target bigint, account bigint) RETURNS page_role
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
