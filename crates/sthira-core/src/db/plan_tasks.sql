CREATE TABLE IF NOT EXISTS plan_tasks (
 id TEXT PRIMARY KEY,
 document_id TEXT NOT NULL REFERENCES artifacts(id),
 status TEXT NOT NULL CHECK(status IN ('running','completed','failed','cancelled','interrupted')),
 payload TEXT NOT NULL,
 updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_plan_tasks_recent ON plan_tasks(updated_at DESC);
CREATE UNIQUE INDEX IF NOT EXISTS idx_plan_tasks_document ON plan_tasks(document_id);
