CREATE TABLE IF NOT EXISTS agent_run_skill_receipts (
 run_id TEXT PRIMARY KEY REFERENCES agent_runs(id) ON DELETE CASCADE,
 payload TEXT NOT NULL CHECK(json_valid(payload) AND length(payload)<=60000),
 created_at INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS agent_run_skill_receipts_immutable BEFORE UPDATE ON agent_run_skill_receipts
BEGIN SELECT RAISE(ABORT,'Agent skill receipts are immutable'); END;
