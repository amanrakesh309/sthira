-- Presets contain suggestions, never executable grants. Historical receipts are immutable.
CREATE TABLE IF NOT EXISTS agent_presets (
    id TEXT PRIMARY KEY CHECK(length(id) BETWEEN 1 AND 200),
    revision INTEGER NOT NULL CHECK(revision>0),
    built_in INTEGER NOT NULL CHECK(built_in IN (0,1)),
    archived INTEGER NOT NULL CHECK(archived IN (0,1)),
    payload TEXT NOT NULL CHECK(json_valid(payload) AND length(payload)<=40000),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS agent_run_preset_receipts (
    run_id TEXT PRIMARY KEY REFERENCES agent_runs(id) ON DELETE CASCADE,
    payload TEXT NOT NULL CHECK(json_valid(payload) AND length(payload)<=60000),
    created_at INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS agent_run_preset_receipts_immutable
BEFORE UPDATE ON agent_run_preset_receipts
BEGIN SELECT RAISE(ABORT,'Agent preset receipts are immutable'); END;
