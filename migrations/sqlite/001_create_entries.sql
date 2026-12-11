-- Safe to run on every start-up.
CREATE TABLE IF NOT EXISTS entries (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    occurred_at   INTEGER NOT NULL,
    kind          TEXT    NOT NULL CHECK (kind IN ('stool', 'urine')),
    bristol       INTEGER CHECK (bristol IS NULL OR (bristol BETWEEN 1 AND 7 AND kind = 'stool')),
    is_normal     INTEGER NOT NULL DEFAULT 0 CHECK (is_normal IN (0, 1)),
    has_pain      INTEGER NOT NULL DEFAULT 0 CHECK (has_pain IN (0, 1)),
    has_straining INTEGER NOT NULL DEFAULT 0 CHECK (has_straining IN (0, 1)),
    has_blood     INTEGER NOT NULL DEFAULT 0 CHECK (has_blood IN (0, 1)),
    note          TEXT    NOT NULL DEFAULT '',
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_entries_occurred_at ON entries (occurred_at);
