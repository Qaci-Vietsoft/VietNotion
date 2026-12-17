ALTER TABLE page_publications
    DROP COLUMN password_hash,
    DROP COLUMN expires_at,
    DROP COLUMN failed_attempts,
    DROP COLUMN locked_until;
