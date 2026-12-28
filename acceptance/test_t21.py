import json
import os
import subprocess
import unittest
from pathlib import Path
from acceptance.proof import observe


class Gate(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = Path(os.environ["HEXEL_TEST_HOME"])

    def run_ui(self, mode, expected, extra_files=()):
        cmd = ["node", "apps/desktop/ui-test.mjs", mode]
        r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=180)
        raw = r.stdout.decode("utf8", "replace")
        self.assertEqual(r.returncode, 0, raw[-2000:])
        report_path = self.home / f"ui-{mode}.json"
        self.assertTrue(report_path.is_file(), raw[-1000:])
        data = json.loads(report_path.read_text(encoding="utf-8"))
        self.assertTrue(data["ok"], data)
        files = {"ui.log": r.stdout, f"ui-{mode}.json": report_path.read_bytes()}
        for name in extra_files:
            p = self.home / name
            if p.is_file():
                files[name] = p.read_bytes()
        observe(
            self,
            stimulus=mode,
            expected=expected,
            observed=json.dumps(data, ensure_ascii=False)[:1000],
            method=" ".join(cmd),
            files=files,
        )

    def test_layouts(self):
        self.run_ui(
            "layouts",
            "light and dark themes, 1280x720, 1920x1080, 150% scale, and 200% text have no overflow or overlap",
            ["light-1280.png", "dark-1280.png", "light-1920.png", "text-200.png"],
        )

    def test_access(self):
        self.run_ui(
            "access",
            "tab order, focus ring, >=4.5:1 contrast in both themes, and reduced motion verified",
            ["access-dark.png"],
        )

    def test_load(self):
        self.run_ui(
            "load",
            "250+ events are paginated in the DOM and controls remain responsive during live updates",
            ["load-paged.png"],
        )

    def test_zoom(self):
        self.run_ui(
            "zoom",
            "Ctrl with plus, minus, 0 and wheel rescales the real window from 50% to 300%, reflows without overflow and is restored on start",
            ["zoom-125.png", "zoom-150.png", "zoom-300.png"],
        )
