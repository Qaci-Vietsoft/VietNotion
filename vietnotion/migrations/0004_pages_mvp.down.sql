DROP TABLE attachments;

DROP INDEX page_blocks_parent_idx;
DROP INDEX page_blocks_order_idx;
ALTER TABLE page_blocks
    DROP CONSTRAINT page_blocks_props_object,
    DROP CONSTRAINT page_blocks_type_known,
    DROP COLUMN props,
    DROP COLUMN position,
    DROP COLUMN parent_block_id,
    DROP COLUMN block_type;

ALTER TABLE pages DROP CONSTRAINT pages_workspace_id_parent_id_fkey;
ALTER TABLE pages ADD CONSTRAINT pages_workspace_id_parent_id_fkey
    FOREIGN KEY (workspace_id, parent_id) REFERENCES pages (workspace_id, id);

DROP INDEX pages_template_idx;
DROP INDEX pages_trash_idx;
ALTER TABLE pages
    DROP CONSTRAINT pages_trash_root_consistent,
    DROP COLUMN is_template,
    DROP COLUMN trash_root_id,
    DROP COLUMN deleted_at;
