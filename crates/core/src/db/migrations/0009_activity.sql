-- Seconds spent studying per calendar day (days are the user's local dates, YYYY-MM-DD).
CREATE TABLE activity (
    day     TEXT PRIMARY KEY,
    seconds INTEGER NOT NULL DEFAULT 0
);
