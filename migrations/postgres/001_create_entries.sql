-- Safe to run on every start-up.
CREATE TABLE IF NOT EXISTS entries (
    id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at   BIGINT   NOT NULL,
    kind          TEXT     NOT NULL CHECK (kind IN ('stool', 'urine')),
    bristol       SMALLINT CHECK (bristol IS NULL OR (bristol BETWEEN 1 AND 7 AND kind = 'stool')),
    is_normal     BOOLEAN  NOT NULL DEFAULT FALSE,
    has_pain      BOOLEAN  NOT NULL DEFAULT FALSE,
    has_straining BOOLEAN  NOT NULL DEFAULT FALSE,
    has_blood     BOOLEAN  NOT NULL DEFAULT FALSE,
    note          TEXT     NOT NULL DEFAULT '',
    created_at    BIGINT   NOT NULL,
    updated_at    BIGINT   NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_entries_occurred_at ON entries (occurred_at);

-- Supabase exposes the public schema through its Data API (PostgREST). Without row level
-- security, anyone holding the public anon key could read and write this table.
-- No policies are defined, so the API roles see nothing; this app connects directly with a
-- role that bypasses RLS.
ALTER TABLE entries ENABLE ROW LEVEL SECURITY;
