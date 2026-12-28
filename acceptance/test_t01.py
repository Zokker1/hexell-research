import json, os, subprocess, tomllib, unittest
from pathlib import Path
from acceptance.proof import observe


def run(*cmd):
    p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=1200)
    if p.returncode:
        raise AssertionError(p.stdout.decode("utf8","replace")[-2400:])
    return p.stdout


class Gate(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.version = tomllib.loads(Path("apps/desktop/src-tauri/Cargo.toml").read_text())["package"]["version"]
        cls.build = run("npm.cmd","--prefix","apps/desktop","run","build")
        run("cargo","build","--locked","-p","hexel-research","--features","custom-protocol")
        home=Path(os.environ["HEXEL_TEST_HOME"])
        os.environ["WEBVIEW2_USER_DATA_FOLDER"]=str(home/"webview")
        cls.window=run("powershell.exe","-NoProfile","-NonInteractive","-File","acceptance/window.ps1",
                       str(Path("target/debug/hexel-research.exe").resolve()))
        cls.labels=" ".join(" ".join(json.loads(cls.window)).split())

    def test_boot(self):
        self.assertIn("Versio "+self.version,self.labels)
        observe(self,stimulus="Windows launch",expected=self.version,observed=self.labels,method="UI Automation, clean exit",files={"uia.json":self.window})

    def test_checks(self):
        self.assertTrue(Path("apps/desktop/package-lock.json").is_file())
        out=run("cargo","test","--workspace","--locked")
        self.assertIn(b"version_matches ... ok",out)
        observe(self,stimulus="Workspace",expected="Build OK",observed="exit 0",method="cargo test, TS and Vite",files={"build.log":self.build,"cargo.log":out})

    def test_offline(self):
        self.assertIn("Paikallinen tila",self.labels)
        self.assertIn("Ei vielä tutkimuksia",self.labels)
        observe(self,stimulus="Empty offline profile",expected="Empty library",observed=self.labels,method="UI Automation",files={"offline.json":self.window})
