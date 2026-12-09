-- Phần lưu trữ cho nhóm chức năng "pages" đợt MVP: thùng rác theo cả cây, mẫu trang,
-- khối có kiểu và thuộc tính riêng, kho tệp đính kèm tách khỏi nội dung trang.

ALTER TABLE pages
    ADD COLUMN deleted_at timestamptz,
    -- Trang gốc của lần xóa: cả cây được khôi phục cùng nhau theo cột này.
    ADD COLUMN trash_root_id bigint,
    ADD COLUMN is_template boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT pages_trash_root_consistent
        CHECK ((deleted_at IS NULL) = (trash_root_id IS NULL));

CREATE INDEX pages_trash_idx ON pages (trash_root_id) WHERE deleted_at IS NOT NULL;
CREATE INDEX pages_template_idx ON pages (workspace_id) WHERE is_template;

-- Trang cha bị xóa vĩnh viễn thì trang con ra cấp ngoài cùng thay vì chặn việc xóa.
ALTER TABLE pages DROP CONSTRAINT pages_workspace_id_parent_id_fkey;
ALTER TABLE pages ADD CONSTRAINT pages_workspace_id_parent_id_fkey
    FOREIGN KEY (workspace_id, parent_id) REFERENCES pages (workspace_id, id)
    ON DELETE SET NULL (parent_id);

ALTER TABLE page_blocks
    ADD COLUMN block_type text NOT NULL DEFAULT 'paragraph',
    ADD COLUMN parent_block_id bigint REFERENCES page_blocks ON DELETE CASCADE,
    -- Thứ tự theo số thực: chèn giữa hai khối không phải đánh số lại cả trang.
    ADD COLUMN position double precision NOT NULL DEFAULT 0,
    ADD COLUMN props jsonb NOT NULL DEFAULT '{}'::jsonb,
    ADD CONSTRAINT page_blocks_type_known CHECK (block_type IN (
        'paragraph', 'heading', 'bulleted_list', 'numbered_list', 'todo', 'quote',
        'code', 'divider', 'image', 'table', 'toggle', 'callout', 'math', 'embed')),
    ADD CONSTRAINT page_blocks_props_object CHECK (jsonb_typeof(props) = 'object');

CREATE INDEX page_blocks_order_idx ON page_blocks (page_id, position, id);
CREATE INDEX page_blocks_parent_idx ON page_blocks (parent_block_id);

-- Kho tệp riêng: nội dung trang chỉ giữ định danh tệp, không giữ dữ liệu tệp.
CREATE TABLE attachments (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    filename text NOT NULL,
    content_type text NOT NULL,
    byte_size bigint NOT NULL CHECK (byte_size > 0 AND byte_size <= 26214400),
    bytes bytea NOT NULL,
    uploaded_by bigint NOT NULL REFERENCES users,
    uploaded_at timestamptz NOT NULL DEFAULT now(),
    CHECK (byte_size = octet_length(bytes))
);
CREATE INDEX attachments_page_idx ON attachments (page_id);
