DROP TABLE workspace_diagram_settings;

-- Lùi di trú này là gỡ hẳn tính năng khối sơ đồ, nên các khối sơ đồ đã có không còn chỗ
-- trong lược đồ cũ: xóa trước, nếu không ràng buộc kiểu khối cũ sẽ không áp lại được.
DELETE FROM page_blocks WHERE block_type = 'diagram';

ALTER TABLE page_blocks DROP CONSTRAINT page_blocks_type_known;
ALTER TABLE page_blocks
    ADD CONSTRAINT page_blocks_type_known CHECK (block_type IN (
        'paragraph', 'heading', 'bulleted_list', 'numbered_list', 'todo', 'quote',
        'code', 'divider', 'image', 'table', 'toggle', 'callout', 'math', 'embed'));
