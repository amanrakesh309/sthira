CREATE TABLE IF NOT EXISTS project_outcomes (
 id TEXT PRIMARY KEY, request_id TEXT NOT NULL UNIQUE, request_hash TEXT NOT NULL,
 project_id TEXT NOT NULL REFERENCES projects(id),
 status TEXT NOT NULL CHECK(status IN ('prepared','running','review','failed','cancelled','dismissed','saved','interrupted')),
 revision INTEGER NOT NULL DEFAULT 1,
 input_json TEXT NOT NULL CHECK(json_valid(input_json)),
 result_json TEXT CHECK(result_json IS NULL OR json_valid(result_json)),
 title TEXT NOT NULL DEFAULT '', draft_md TEXT NOT NULL DEFAULT '',
 error TEXT, artifact_id TEXT REFERENCES artifacts(id), save_hash TEXT,
 created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_project_outcomes_project ON project_outcomes(project_id,created_at DESC);
CREATE TABLE IF NOT EXISTS outcome_lineage (
 artifact_id TEXT NOT NULL REFERENCES artifacts(id) ON DELETE CASCADE,
 source_id TEXT NOT NULL REFERENCES artifacts(id),
 run_id TEXT NOT NULL REFERENCES project_outcomes(id),
 source_version INTEGER NOT NULL, source_hash TEXT NOT NULL,
 PRIMARY KEY(artifact_id,source_id)
);
CREATE INDEX IF NOT EXISTS idx_outcome_lineage_source ON outcome_lineage(source_id,artifact_id);
