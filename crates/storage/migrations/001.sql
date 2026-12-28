CREATE TABLE runs(
 id TEXT PRIMARY KEY NOT NULL, rev INTEGER NOT NULL, seq INTEGER NOT NULL,
 epoch INTEGER NOT NULL, goal_rev INTEGER NOT NULL, snapshot TEXT NOT NULL CHECK(json_valid(snapshot))
);
CREATE TABLE events(
 run_id TEXT NOT NULL REFERENCES runs(id), seq INTEGER NOT NULL, rev INTEGER NOT NULL,
 command_id TEXT NOT NULL, request TEXT NOT NULL, payload TEXT NOT NULL CHECK(json_valid(payload)),
 created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 PRIMARY KEY(run_id,seq), UNIQUE(run_id,command_id)
);
CREATE TABLE goals(run_id TEXT NOT NULL REFERENCES runs(id), goal_rev INTEGER NOT NULL,
 objective TEXT NOT NULL, PRIMARY KEY(run_id,goal_rev));
