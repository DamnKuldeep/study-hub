-- What the AI reads: every document cut into small passages, each with a position (page, line or
-- second) so an answer can link back to it. Vectors are the passages' meaning as numbers.
CREATE TABLE chunks (
    id      INTEGER PRIMARY KEY,
    item_id TEXT    NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    ord     INTEGER NOT NULL,            -- order inside the item, for reading neighbours
    anchor  TEXT    NOT NULL DEFAULT '', -- "p:12", "l:40", "t:90"
    text    TEXT    NOT NULL
);
CREATE INDEX chunks_item ON chunks(item_id, ord);

-- One row per item that has been cut up. The hash says which text it was cut from.
CREATE TABLE chunk_state (
    item_id TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    hash    TEXT NOT NULL
);

-- Which embedding model made the vector; vectors from another model are never compared.
CREATE TABLE chunk_vecs (
    chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
    model    TEXT NOT NULL,
    vec      BLOB NOT NULL
);

CREATE VIRTUAL TABLE chunk_fts USING fts5(
    text, content = 'chunks', content_rowid = 'id',
    tokenize = 'porter unicode61 remove_diacritics 2'
);
CREATE TRIGGER chunks_ai AFTER INSERT ON chunks BEGIN
    INSERT INTO chunk_fts(rowid, text) VALUES (NEW.id, NEW.text);
END;
CREATE TRIGGER chunks_ad AFTER DELETE ON chunks BEGIN
    INSERT INTO chunk_fts(chunk_fts, rowid, text) VALUES ('delete', OLD.id, OLD.text);
END;
