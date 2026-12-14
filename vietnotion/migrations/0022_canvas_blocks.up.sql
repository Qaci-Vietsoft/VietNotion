-- Khối "bảng vẽ tự do": một không gian vẽ vô tận (nét tay, hình, mũi tên, chữ) mở toàn màn hình.
-- Các phần tử nằm trong `props.scene` của khối, bản xem trước SVG trong `props.preview`.
ALTER TABLE page_blocks DROP CONSTRAINT page_blocks_type_known;
ALTER TABLE page_blocks
    ADD CONSTRAINT page_blocks_type_known CHECK (block_type IN (
        'paragraph', 'heading', 'bulleted_list', 'numbered_list', 'todo', 'quote',
        'code', 'divider', 'image', 'table', 'toggle', 'callout', 'math', 'embed',
        'diagram', 'handwriting', 'canvas'));
