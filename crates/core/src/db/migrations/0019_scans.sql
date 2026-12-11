-- Pages of documents that have no text of their own (scans, photos of pages), and the text a vision model read from them.
CREATE TABLE doc_pages (
    item_id TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    total   INTEGER NOT NULL
);
CREATE TABLE page_gaps (
    item_id TEXT    NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    page    INTEGER NOT NULL,
    PRIMARY KEY (item_id, page)
);
CREATE TABLE ocr_pages (
    item_id TEXT    NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    page    INTEGER NOT NULL,
    text    TEXT    NOT NULL,
    PRIMARY KEY (item_id, page)
);
