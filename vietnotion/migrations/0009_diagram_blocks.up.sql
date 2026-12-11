-- Khối sơ đồ viết bằng chữ (Mermaid, PlantUML).
--
-- Nguyên văn sơ đồ nằm ở `content` như mọi khối khác, nên không cần cột mới: chỉ thêm
-- 'diagram' vào danh sách kiểu khối được phép, và một bảng cấu hình cho mỗi không gian để
-- quản trị viên tắt hẳn PlantUML (PlantUML cần Java và chạy ở tiến trình riêng).

ALTER TABLE page_blocks DROP CONSTRAINT page_blocks_type_known;
ALTER TABLE page_blocks
    ADD CONSTRAINT page_blocks_type_known CHECK (block_type IN (
        'paragraph', 'heading', 'bulleted_list', 'numbered_list', 'todo', 'quote',
        'code', 'divider', 'image', 'table', 'toggle', 'callout', 'math', 'embed',
        'diagram'));

-- Không có hàng nào thì PlantUML coi như đang bật: không gian mới dùng được ngay mà không
-- cần ghi gì, chỉ khi quản trị viên tắt mới sinh ra một hàng.
CREATE TABLE workspace_diagram_settings (
    workspace_id bigint PRIMARY KEY REFERENCES workspaces ON DELETE CASCADE,
    plantuml_enabled boolean NOT NULL DEFAULT true,
    updated_by bigint REFERENCES users,
    updated_at timestamptz NOT NULL DEFAULT now()
);
