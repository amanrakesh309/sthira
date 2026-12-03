CREATE TABLE IF NOT EXISTS external_tool_connections (
 id TEXT PRIMARY KEY, name TEXT NOT NULL, config_json TEXT NOT NULL,
 enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)), revision INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS agent_tool_grants (
 run_id TEXT NOT NULL REFERENCES agent_runs(id) ON DELETE CASCADE,
 connection_id TEXT NOT NULL REFERENCES external_tool_connections(id), revision INTEGER NOT NULL,
 PRIMARY KEY(run_id,connection_id)
);
