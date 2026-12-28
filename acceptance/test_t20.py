import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from acceptance.proof import observe
from acceptance.rust import check


class Gate(unittest.TestCase):
    def run_browser_test(self, mode, expected):
        with tempfile.TemporaryDirectory(prefix="hexel-t20-") as tmp:
            cmd = ["node", "workers/browser/test_browser.mjs", mode, tmp]
            r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=90)
            raw = r.stdout.decode("utf8", "replace")
            self.assertEqual(r.returncode, 0, raw[-2000:])
            result = json.loads(Path(tmp, "report.json").read_text(encoding="utf-8"))
            self.assertTrue(result["ok"], result)
            files = {"browser.log": r.stdout, "report.json": Path(tmp, "report.json").read_bytes()}
            png = Path(tmp, "page.png")
            if png.is_file():
                files["page.png"] = png.read_bytes()
            observe(
                self,
                stimulus=mode,
                expected=expected,
                observed=json.dumps(result, ensure_ascii=False)[:1000],
                method=" ".join(cmd),
                files=files,
            )

    def test_browser(self):
        self.run_browser_test(
            "dynamic",
            "JS-rendered DOM extract and PNG screenshot match same version inside isolated Playwright",
        )

    def test_egress(self):
        self.run_browser_test(
            "egress",
            "subrequest, redirect, and download cannot bypass egress policy; forbidden origin gets 0 hits",
        )

    def test_mcp(self):
        check(self, "hexel-tools")
