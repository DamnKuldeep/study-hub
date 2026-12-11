-- Playlists are items; their videos are items whose parent_id points at the playlist.
ALTER TABLE items ADD COLUMN parent_id   TEXT REFERENCES items(id) ON DELETE CASCADE;
ALTER TABLE items ADD COLUMN position    INTEGER NOT NULL DEFAULT 0;
ALTER TABLE items ADD COLUMN external_id TEXT;              -- e.g. the YouTube video id
ALTER TABLE items ADD COLUMN duration    INTEGER NOT NULL DEFAULT 0;  -- seconds
ALTER TABLE items ADD COLUMN progress    INTEGER NOT NULL DEFAULT 0;  -- seconds watched up to
CREATE INDEX idx_items_parent ON items(parent_id, position);
