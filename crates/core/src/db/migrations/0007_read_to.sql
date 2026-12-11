-- For documents: the page you've finished reading up to (you set it yourself).
ALTER TABLE items ADD COLUMN read_to INTEGER NOT NULL DEFAULT 0;
