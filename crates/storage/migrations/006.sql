CREATE TABLE memories(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL,goal_rev INTEGER NOT NULL,locator TEXT NOT NULL,body TEXT NOT NULL,summary TEXT NOT NULL,required INTEGER NOT NULL,FOREIGN KEY(run_id,goal_rev) REFERENCES goals, UNIQUE(run_id,goal_rev,locator));
CREATE TABLE memory_grants(memory_id INTEGER REFERENCES memories ON DELETE CASCADE,profile TEXT NOT NULL,PRIMARY KEY(memory_id,profile));
CREATE TABLE permission_version(id INTEGER PRIMARY KEY, rev INTEGER NOT NULL);
INSERT INTO permission_version VALUES(1,0);
CREATE TRIGGER invalidate_session AFTER DELETE ON memory_grants BEGIN
UPDATE permission_version SET rev=rev+1 WHERE id=1;
END;
CREATE VIRTUAL TABLE memory_fts USING fts5(body, summary,content='memories',content_rowid='id');
CREATE TRIGGER memory_add AFTER INSERT ON memories BEGIN
INSERT INTO memory_fts(rowid,body,summary) VALUES(new.id,new.body,new.summary);
END;
CREATE TRIGGER memory_remove AFTER DELETE ON memories BEGIN
INSERT INTO memory_fts(memory_fts,rowid,body,summary) VALUES('delete',old.id,old.body,old.summary);
END;
