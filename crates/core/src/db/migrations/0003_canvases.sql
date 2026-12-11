-- Excalidraw drawings attached to an item: a video (pinned to a second) or a PDF page.
CREATE TABLE canvases (
    id         TEXT PRIMARY KEY,
    item_id    TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    anchor     TEXT,                 -- "t:93", "p:4" or none
    title      TEXT NOT NULL DEFAULT '',
    scene      TEXT NOT NULL DEFAULT '{}',   -- Excalidraw elements and images as JSON
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_canvases_item ON canvases(item_id);
