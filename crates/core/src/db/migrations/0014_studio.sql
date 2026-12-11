-- Study material the AI made from some sources: flashcards, quizzes, summaries, maps.
-- `content` is Markdown for written pieces and JSON for the structured ones.
CREATE TABLE studio (
    id         TEXT PRIMARY KEY,
    kind       TEXT    NOT NULL,   -- summary | guide | report | flashcards | quiz | mindmap | flowchart | timeline
    title      TEXT    NOT NULL,
    scope      TEXT    NOT NULL,   -- JSON: what it was made from, so it can be remade
    scope_name TEXT    NOT NULL,   -- how that was described at the time
    content    TEXT    NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX studio_recent ON studio(created_at DESC);
