-- One full-text index over everything you can search for. Triggers keep it current,
-- so no other code has to remember to update it.
--   kind:   item | note | mark | canvas | doc
--   ref:    id of the note / mark / canvas (the item's own id for kind item)
--   anchor: where inside the item: "p:12" (page), "t:90" (second), "l:40" (line) or empty
CREATE VIRTUAL TABLE search USING fts5(
    title, body,
    kind UNINDEXED, item_id UNINDEXED, ref UNINDEXED, anchor UNINDEXED,
    tokenize = 'porter unicode61 remove_diacritics 2'
);

INSERT INTO search(title, body, kind, item_id, ref, anchor) SELECT title, '', 'item', id, id, '' FROM items;
INSERT INTO search(title, body, kind, item_id, ref, anchor) SELECT '', body, 'note', item_id, id, COALESCE(anchor, '') FROM notes;
INSERT INTO search(title, body, kind, item_id, ref, anchor) SELECT title, '', 'canvas', item_id, id, '' FROM canvases WHERE title <> '';

-- items
CREATE TRIGGER search_item_add AFTER INSERT ON items BEGIN
    INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES (NEW.title, '', 'item', NEW.id, NEW.id, '');
END;
CREATE TRIGGER search_item_rename AFTER UPDATE OF title ON items BEGIN
    UPDATE search SET title = NEW.title WHERE kind = 'item' AND ref = NEW.id;
END;
CREATE TRIGGER search_item_gone AFTER DELETE ON items BEGIN
    DELETE FROM search WHERE item_id = OLD.id;
END;

-- notes
CREATE TRIGGER search_note_add AFTER INSERT ON notes BEGIN
    INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES ('', NEW.body, 'note', NEW.item_id, NEW.id, COALESCE(NEW.anchor, ''));
END;
CREATE TRIGGER search_note_edit AFTER UPDATE ON notes BEGIN
    UPDATE search SET body = NEW.body, anchor = COALESCE(NEW.anchor, '') WHERE kind = 'note' AND ref = NEW.id;
END;
CREATE TRIGGER search_note_gone AFTER DELETE ON notes BEGIN
    DELETE FROM search WHERE kind = 'note' AND ref = OLD.id;
END;

-- canvases (by name)
CREATE TRIGGER search_canvas_add AFTER INSERT ON canvases BEGIN
    INSERT INTO search(title, body, kind, item_id, ref, anchor) VALUES (NEW.title, '', 'canvas', NEW.item_id, NEW.id, '');
END;
CREATE TRIGGER search_canvas_rename AFTER UPDATE OF title ON canvases BEGIN
    UPDATE search SET title = NEW.title WHERE kind = 'canvas' AND ref = NEW.id;
END;
CREATE TRIGGER search_canvas_gone AFTER DELETE ON canvases BEGIN
    DELETE FROM search WHERE kind = 'canvas' AND ref = OLD.id;
END;

-- highlights, typed text and comments on PDFs
CREATE TRIGGER search_mark_add AFTER INSERT ON annotations
WHEN trim(COALESCE(json_extract(NEW.data, '$.text'), '') || COALESCE(NEW.comment, '')) <> '' BEGIN
    INSERT INTO search(title, body, kind, item_id, ref, anchor)
    VALUES ('', trim(COALESCE(json_extract(NEW.data, '$.text'), '') || ' ' || COALESCE(NEW.comment, '')), 'mark', NEW.item_id, NEW.id, 'p:' || NEW.page);
END;
CREATE TRIGGER search_mark_edit AFTER UPDATE OF data, comment ON annotations BEGIN
    DELETE FROM search WHERE kind = 'mark' AND ref = NEW.id;
    INSERT INTO search(title, body, kind, item_id, ref, anchor)
    SELECT '', trim(COALESCE(json_extract(NEW.data, '$.text'), '') || ' ' || COALESCE(NEW.comment, '')), 'mark', NEW.item_id, NEW.id, 'p:' || NEW.page
    WHERE trim(COALESCE(json_extract(NEW.data, '$.text'), '') || COALESCE(NEW.comment, '')) <> '';
END;
CREATE TRIGGER search_mark_gone AFTER DELETE ON annotations BEGIN
    DELETE FROM search WHERE kind = 'mark' AND ref = OLD.id;
END;
