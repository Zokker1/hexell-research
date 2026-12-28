CREATE TABLE sources(run_id TEXT NOT NULL REFERENCES runs(id),url TEXT NOT NULL, PRIMARY KEY(run_id,url));
CREATE TABLE source_versions(run_id TEXT NOT NULL,url TEXT NOT NULL,hash TEXT NOT NULL,mime TEXT NOT NULL,origin_hint TEXT,fetched TEXT DEFAULT CURRENT_TIMESTAMP,PRIMARY KEY(run_id,url,hash),FOREIGN KEY(run_id,url) REFERENCES sources);
CREATE TABLE fragments(run_id TEXT NOT NULL,url TEXT NOT NULL,hash TEXT NOT NULL,paragraph INTEGER NOT NULL CHECK(paragraph>0),PRIMARY KEY(run_id,url,hash,paragraph),FOREIGN KEY(run_id,url,hash) REFERENCES source_versions);
