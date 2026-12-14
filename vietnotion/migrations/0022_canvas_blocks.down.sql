DELETE FROM page_blocks WHERE block_type = 'canvas';
ALTER TABLE page_blocks DROP CONSTRAINT page_blocks_type_known;
ALTER TABLE page_blocks
    ADD CONSTRAINT page_blocks_type_known CHECK (block_type IN (
        'paragraph', 'heading', 'bulleted_list', 'numbered_list', 'todo', 'quote',
        'code', 'divider', 'image', 'table', 'toggle', 'callout', 'math', 'embed',
        'diagram', 'handwriting'));
