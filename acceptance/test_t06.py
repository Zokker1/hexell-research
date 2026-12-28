import os,subprocess,unittest
from pathlib import Path
from acceptance.proof import observe
from acceptance.test_t01 import run

class Gate(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        run("npm.cmd","--prefix","apps/desktop","run","build")
        run("cargo","build","--locked","-p","hexel-research","--features","custom-protocol")
        cls.data=run("node","apps/desktop/demo-test.mjs")

    def test_journey(self):
        image=(Path(os.environ["HEXEL_TEST_HOME"])/"demo.png").read_bytes()
        self.assertTrue(image.startswith(b"\x89PNG"))
        self.assertEqual(self.data.count("Demoaineisto".encode()),2)
        observe(self,stimulus="Demo",expected="same report after restart",observed=self.data.decode(),method="WebView2 restart",files={"demo.png":image,"run.json":self.data})

    def test_buttons(self):
        self.assertIn("Pysäytetty".encode(),self.data)
        observe(self,stimulus="Keyboard",expected="pause, resume, steer, finish, stop",observed=self.data.decode(),method="Playwright keyboard",files={"controls.json":self.data})

    def test_events(self):
        out=run("node","--input-type=module","-e","""import {merge} from './apps/desktop/src/events.mjs';
        import assert from 'node:assert/strict';
        const db=[[1,'a'],[2,'b'],[3,'c']];
        const partial=merge([],[db[0],db[2]]);assert.equal(partial.length,1);
        const retry=merge(partial,db.filter(r=>r[0]>=partial.at(-1)[0]));
        assert.deepEqual(retry,db);console.log(JSON.stringify(retry))""")
        observe(self,stimulus="gap and duplicate",expected="1,2,3",observed=out.decode(),method="node production merge",files={"events.json":out})
