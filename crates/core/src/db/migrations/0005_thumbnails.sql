-- A small picture for videos and playlists, stored in the vault like any other file.
ALTER TABLE items ADD COLUMN thumb_hash TEXT REFERENCES blobs(hash);
