-- Marks on a PDF page. Positions are fractions of the page (0..1), so they survive zooming.
CREATE TABLE annotations (
    id         TEXT PRIMARY KEY,
    item_id    TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    page       INTEGER NOT NULL,
    kind       TEXT NOT NULL,          -- 'highlight' or 'ink'
    color      TEXT NOT NULL,
    data       TEXT NOT NULL,          -- JSON: highlight {rects, text}; ink {points, width}
    comment    TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_annotations_item ON annotations(item_id, page);
