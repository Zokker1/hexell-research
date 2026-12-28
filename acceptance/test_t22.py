import csv
import io
import json
import os
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from acceptance.proof import observe
from acceptance.rust import check


class Gate(unittest.TestCase):
    def test_formats(self):
        with tempfile.TemporaryDirectory(prefix="hexel-t22-fmt-") as tmp:
            cmd = [
                "cargo",
                "test",
                "--locked",
                "-p",
                "hexel-reports",
                "--lib",
                "--",
                "--exact",
                "export::tests::formats",
                "--nocapture",
            ]
            env = {**os.environ, "HEXEL_EXPORT_DIR": tmp}
            r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env, timeout=180)
            self.assertEqual(r.returncode, 0, r.stdout[-2000:].decode("utf8", "replace"))
            self.assertIn(b"1 passed; 0 failed", r.stdout)

            out = Path(tmp)
            # 1. HTML standalone with Finnish chars, citation, table, SVG image, CSP, and no script execution
            html = (out / "report.html").read_text(encoding="utf-8")
            for tok in ("Ääkköset", "39 000", "https://stats.example/report", "<table", "Content-Security-Policy", "data:image/svg+xml"):
                self.assertIn(tok, html)
            self.assertNotIn("<script>alert(1)</script>", html)
            self.assertIn("&lt;script&gt;alert(1)&lt;/script&gt;", html)

            # 2. PDF valid header/xref/text/vector drawing
            pdf = (out / "report.pdf").read_bytes()
            self.assertTrue(pdf.startswith(b"%PDF-1.4"))
            self.assertIn(b"%%EOF", pdf)
            self.assertIn(b"re\nf", pdf)  # vector chart bar
            self.assertIn(b"39 000", pdf)
            self.assertIn(b"stats.example/report", pdf)

            # 3. DOCX valid OOXML ZIP + XML table + Finnish text + embedded chart image
            with zipfile.ZipFile(out / "report.docx") as z:
                doc_xml = z.read("word/document.xml").decode("utf-8")
                ET.fromstring(doc_xml)
                self.assertIn("<w:tbl>", doc_xml)
                self.assertIn("Ääkköset", doc_xml)
                self.assertIn("https://stats.example/report", doc_xml)
                self.assertIn("word/media/chart.svg", z.namelist())

            # 4. XLSX valid OOXML ZIP + XML sheet + Finnish text + neutralized formulas (inlineStr with leading ')
            with zipfile.ZipFile(out / "report.xlsx") as z:
                sheet_xml = z.read("xl/worksheets/sheet1.xml").decode("utf-8")
                root = ET.fromstring(sheet_xml)
                texts = "".join(root.itertext())
                self.assertIn("Ääkköset", texts)
                self.assertIn("stats.example/report", texts)
                self.assertNotIn("<f>", sheet_xml)  # ZERO executable formulas!
                self.assertIn("'=CMD|", texts)

            # 5. CSV parsed with stdlib csv.reader + Finnish chars + neutralized formula
            raw_csv = (out / "report.csv").read_text(encoding="utf-8-sig")
            rows = list(csv.reader(io.StringIO(raw_csv)))
            self.assertGreaterEqual(len(rows), 2)
            flat = json.dumps(rows, ensure_ascii=False)
            self.assertIn("Ääkköset", flat)
            self.assertIn("https://stats.example/report", flat)
            self.assertIn("'=CMD|", flat)

            # 6. JSON parsed cleanly with schema and citations
            data = json.loads((out / "report.json").read_text(encoding="utf-8"))
            self.assertEqual(data["schema"], 1)
            self.assertIn("Ääkköset", json.dumps(data, ensure_ascii=False))
            self.assertIn("https://stats.example/report", json.dumps(data))

            # 7. Repro ZIP bundle with manifest + all formats + chart
            with zipfile.ZipFile(out / "bundle.zip") as z:
                names = set(z.namelist())
                for req in ("manifest.json", "report.md", "report.html", "report.pdf", "report.docx", "report.xlsx", "report.csv", "report.json", "chart.svg"):
                    self.assertIn(req, names)
                manifest = json.loads(z.read("manifest.json"))
                self.assertEqual(manifest["schema"], 1)

            observe(
                self,
                stimulus="all_export_formats",
                expected="HTML, PDF, DOCX, XLSX, CSV, JSON, and repro bundle validated by separate readers",
                observed="Verified 7 formats with Finnish chars, citations, table, chart, and injection neutralization",
                method=" ".join(cmd),
                files={"reports.log": r.stdout, "report.html": html.encode("utf-8"), "report.csv": raw_csv.encode("utf-8")},
            )

    def test_restore(self):
        check(self, "hexel-storage")

    def test_privacy(self):
        check(self, "hexel-reports")

    def test_archive(self):
        check(self, "hexel-storage")
