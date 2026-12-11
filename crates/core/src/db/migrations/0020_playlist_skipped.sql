-- Videos of a playlist the user chose not to add (or removed), so "check for new videos" doesn't offer them as new.
CREATE TABLE playlist_skipped (
  playlist_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  external_id TEXT NOT NULL,
  PRIMARY KEY (playlist_id, external_id)
);
