-- Khối viết tay: từng nét là một dãy điểm kèm màu và độ dày, nằm trong `props` của khối.
-- Không có cột mới nào: nét vẽ **không** phải ảnh, nên không cần chỗ chứa nhị phân.

ALTER TABLE page_blocks DROP CONSTRAINT page_blocks_type_known;
ALTER TABLE page_blocks
    ADD CONSTRAINT page_blocks_type_known CHECK (block_type IN (
        'paragraph', 'heading', 'bulleted_list', 'numbered_list', 'todo', 'quote',
        'code', 'divider', 'image', 'table', 'toggle', 'callout', 'math', 'embed',
        'diagram', 'handwriting'));
