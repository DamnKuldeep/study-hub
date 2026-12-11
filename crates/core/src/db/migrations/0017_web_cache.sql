-- Web pages the AI has read, kept for a day so the same page isn't fetched twice.
CREATE TABLE web_cache (
    url        TEXT PRIMARY KEY,
    title      TEXT    NOT NULL,
    body       TEXT    NOT NULL,
    fetched_at INTEGER NOT NULL
);
