-- Conversations with the AI. Everything said is kept; `summary` is only what gets sent to the model
-- in place of the older messages once the conversation is long.
CREATE TABLE chats (
    id           TEXT PRIMARY KEY,
    title        TEXT    NOT NULL,
    scope        TEXT    NOT NULL,            -- JSON: which items, folders and tags the AI may read
    scope_key    TEXT    NOT NULL,            -- the same scope as a short comparable string
    summary      TEXT    NOT NULL DEFAULT '',
    summary_upto INTEGER NOT NULL DEFAULT 0,  -- messages with ord below this are folded into the summary
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL
);
CREATE INDEX chats_recent ON chats(updated_at DESC);
CREATE INDEX chats_scope ON chats(scope_key, updated_at DESC);

CREATE TABLE messages (
    id         TEXT PRIMARY KEY,
    chat_id    TEXT    NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    ord        INTEGER NOT NULL,
    role       TEXT    NOT NULL,              -- user | assistant
    content    TEXT    NOT NULL,
    extra      TEXT    NOT NULL DEFAULT '{}', -- JSON: the passages used and the steps taken
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX messages_order ON messages(chat_id, ord);
