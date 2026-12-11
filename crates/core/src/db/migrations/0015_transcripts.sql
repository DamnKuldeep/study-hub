-- What was said in a video or recording, with the second each line starts at. Kept once; every chat
-- and study tool reuses it. The text is also cut into passages (see knowledge) so it can be searched.
CREATE TABLE transcripts (
    item_id    TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    source     TEXT    NOT NULL,   -- captions | auto-captions | speech (made from the audio on this computer)
    lang       TEXT    NOT NULL DEFAULT 'en',
    segments   TEXT    NOT NULL,   -- JSON: [[startSeconds, "text"], ...]
    created_at INTEGER NOT NULL
);
