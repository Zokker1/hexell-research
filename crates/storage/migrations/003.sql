CREATE TABLE budgets(run_id TEXT PRIMARY KEY REFERENCES runs(id),currency TEXT NOT NULL,price_version TEXT NOT NULL,money INTEGER, searches INTEGER);
CREATE TABLE attempts(run_id TEXT REFERENCES budgets(run_id),id TEXT,epoch INTEGER NOT NULL,reserved INTEGER NOT NULL,actual INTEGER,search INTEGER NOT NULL,job TEXT NOT NULL,state TEXT NOT NULL,PRIMARY KEY(run_id,id));
CREATE INDEX pending ON attempts(run_id,state);
CREATE TABLE ledger(run_id TEXT,id TEXT,kind TEXT,amount INTEGER,at TEXT DEFAULT CURRENT_TIMESTAMP,PRIMARY KEY(run_id,id,kind));
CREATE TRIGGER reserve_entry AFTER INSERT ON attempts BEGIN INSERT INTO ledger(run_id,id,kind,amount) VALUES(new.run_id,new.id,'queued',new.reserved); END;
CREATE TRIGGER payment_entry AFTER UPDATE OF state ON attempts WHEN old.state!=new.state BEGIN INSERT INTO ledger(run_id,id,kind,amount) VALUES(new.run_id,new.id,new.state,new.actual); END;
