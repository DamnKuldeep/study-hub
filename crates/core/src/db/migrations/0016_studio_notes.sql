-- Notes the AI took on a group of passages, kept so the same text is never read twice.
-- The key identifies the exact text and the instructions used, so edited files are simply read again.
CREATE TABLE studio_notes (
    key        TEXT PRIMARY KEY,
    notes      TEXT    NOT NULL,
    created_at INTEGER NOT NULL
);
