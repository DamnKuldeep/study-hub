-- A canvas is either saved or a draft. Edits are autosaved into draft_scene and
-- only become the canvas's scene when the user presses Save.
ALTER TABLE canvases ADD COLUMN saved       INTEGER NOT NULL DEFAULT 1;
ALTER TABLE canvases ADD COLUMN draft_scene TEXT;
-- Earlier versions created a row on every click; drop the ones that stayed empty.
DELETE FROM canvases WHERE scene = '{}' OR scene LIKE '{"elements":[],%';
