import os, unittest, sqlite3
from pathlib import Path
from acceptance.proof import observe
from acceptance.test_t01 import run

class Gate(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home=Path(os.environ['HEXEL_TEST_HOME'])
        run("npm.cmd","--prefix","apps/desktop","run","build")
        def build(features):
            run("cargo","build","--locked","-p","hexel-research","--features",features)
        def app(mode):
            return run("node","apps/desktop/research-test.mjs",mode)
        try:
            build("custom-protocol,fixture")
            cls.good=app("good")
            cls.broken=app("broken")
        finally:
            build("custom-protocol")
        cls.normal=app("normal")

    def proof(self,title,raw,expected,extra=None):
        self.assertIn(expected.encode(),raw)
        observe(self,stimulus=title,expected=expected,observed=raw.decode(),method="Windows WebView2 production IPC",files={"log.txt":raw,**(extra or {})})

    def test_e2e(self):
        with sqlite3.connect(self.home/"library.sqlite") as db:
            self.assertEqual(db.execute("select count(*) from fragments").fetchone()[0],4)
            self.assertNotIn("DO_NOT_KEEP",str(db.execute("select payload from events").fetchall()))
        self.proof("offline search",self.good,"VERKKO · Valmis",{"report.png":(self.home/"research.png").read_bytes()})

    def test_revision(self):
        log=run("cargo","test","--locked","-p","hexel-engine","--lib","--","--exact","tests::revision")
        self.assertIn(b"1 passed; 0 failed",log)
        self.proof("select v2",self.good,"Muuttuneet osiot",{"rust.log":log})

    def test_fallback(self):
        self.assertIn(b"39 000",self.broken)
        self.proof("writer offline",self.broken,"Väliraportti")

    def test_export(self):
        [file]=self.home.glob("web-*.md")
        raw=file.read_bytes()
        for token in (b"39 000",b"kappale 2",b"SHA-256",b"https://stats.example/report"):
            self.assertIn(token,raw)
        self.proof("open independent Markdown",raw,"Tutkimusraportti",{"export.md":raw})

    def test_no_mock(self):
        with sqlite3.connect(self.home/"library.sqlite") as db:
            self.assertEqual(db.execute("select count(*) from runs").fetchone()[0],2)
        self.proof("normal binary without credentials",self.normal,"DeepSeek- ja Brave-avaimet tarvitaan",{"settings.png":(self.home/"providers.png").read_bytes()})
