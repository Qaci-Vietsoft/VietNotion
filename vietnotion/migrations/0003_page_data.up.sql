CREATE TABLE page_blocks (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    content text NOT NULL
);

CREATE TABLE page_comments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    page_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    author_id bigint NOT NULL REFERENCES users,
    content text NOT NULL
);

CREATE TABLE page_links (
    source_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    target_id bigint NOT NULL REFERENCES pages ON DELETE CASCADE,
    PRIMARY KEY (source_id, target_id)
);
CREATE INDEX page_links_target_idx ON page_links (target_id);
CREATE INDEX page_blocks_page_idx ON page_blocks (page_id, id);
CREATE INDEX page_comments_page_idx ON page_comments (page_id, id);
