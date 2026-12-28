"""Synthetic gate tests in a new temporary directory. --full walks T01-T24."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FULL = sys.argv[1:] == ["--full"]
if sys.argv[1:] and not FULL:
    raise SystemExit("usage: python scripts/selftest.py [--full]")


def run(cmd, rc):
    p = subprocess.run([sys.executable, "-B", "scripts/gate.py", *cmd.split()], cwd=base,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=dict(os.environ, PYTHONUTF8="1"))
    if p.returncode != rc:
        raise RuntimeError(f"{cmd} expected {rc}, got {p.returncode}\n" + p.stdout.decode("utf-8", "replace"))
    print("OK", cmd, "expected", rc, flush=True)


def fixture(row, mode="normal"):
    key = row["id"].lower()
    body = """import os, unittest
from pathlib import Path
from acceptance.proof import observe

class Gate(unittest.TestCase):
    def measure(self):
        actual = sum([2, 2])
        self.assertEqual(actual, 4)
        self.assertEqual(os.environ['HEXEL_OFFLINE'], '1')
        self.assertTrue(Path(os.environ['HEXEL_TEST_HOME']).is_dir())
        observe(self, stimulus="2+2", expected="4", observed=str(actual),
                method="synthetic", files={"sample.txt": str(actual).encode()})
"""
    for test in row["tests"]:
        statement = {"skip": "self.skipTest('skipped')", "fail": "self.fail('negative')",
                     "no-proof": "self.assertTrue(True)"}.get(mode, "self.measure()")
        body += f'    def {test}(self):\n        """Synthetic output with a docstring."""\n        {statement}\n'
    if mode == "fake":
        body = "import unittest\nclass Dummy(unittest.TestCase):\n    def test_dummy(self): pass\n"
        for test in row["tests"]:
            body += f'print("{test} (acceptance.test_{key}.Gate.{test}) ... ok", flush=True)\n'
    (base / "acceptance" / ("test_" + key + ".py")).write_text(body, encoding="utf-8")


with tempfile.TemporaryDirectory() as tmp:
    base = Path(tmp) / "Tyhjä testi"
    base.mkdir()
    for folder in ("tasks", "docs", "scripts", "contracts", "benchmarks", "acceptance", "evidence"):
        (base / folder).mkdir()
    for pattern in ("*.md", "tasks/*.md", "docs/*.md", "scripts/*.py", "contracts/*.json",
                    "benchmarks/*.json", "acceptance/__init__.py", "acceptance/proof.py",
                    "acceptance/gates.json", "evidence/*.md"):
        for f in ROOT.glob(pattern):
            shutil.copyfile(f, base / f.relative_to(ROOT))
    # Validate the real document tree separately. A future README may link to
    # product files deliberately not copied into this synthetic fixture.
    subprocess.run([sys.executable, "-B", "scripts/gate.py", "check"], cwd=ROOT, check=True)
    for f in [*base.glob("*.md"), *(base / "docs").glob("*.md"), *(base / "evidence").glob("*.md")]:
        if f.name != "ROADMAP.md":
            f.write_text("fixture", encoding="utf-8")
    manifest = base / "acceptance/gates.json"
    original = manifest.read_bytes()
    rows = json.loads(original)
    run("check", 0)
    manifest.write_text(json.dumps(rows[:1]), encoding="utf-8")
    run("check", 2)
    manifest.write_bytes(original)
    run("verify", 1)
    run("run T02", 2)
    run("run T01", 1)
    for mode in ("skip", "fail", "no-proof", "fake"):
        fixture(rows[0], mode)
        run("run T01", 1)
        if mode == "fake":
            f = sorted((base / "evidence/runs").glob("*/receipt.json"))[-1]
            if "Missing or failing test" not in json.loads(f.read_bytes())["reason"]:
                raise RuntimeError("Spoofed console output was accepted")
    for row in rows:
        fixture(row)
    run("focus T02", 0)
    run("run T02", 2)
    for row in rows if FULL else rows[:2]:
        run("run " + row["id"], 0)
    run("status", 0)
    run("verify", 0 if FULL else 1)
    (base / "CURRENT.md").write_text("handoff")
    run("verify", 0 if FULL else 1)
    (base / "change.rs").write_text("changed")
    run("verify", 1)
    run("run T24" if FULL else "run T02", 0)
    run("verify", 0 if FULL else 1)
    d = sorted((base / "evidence/runs").iterdir())[-1]
    extra = d / "unexpected.txt"
    extra.write_text("untracked")
    run("verify", 2)
    extra.unlink()
    (d / "T02.log").write_text("tampered")
    run("verify", 2)
    print("SELFTEST OK. Synthetic fixtures only. No project gate passed.")
