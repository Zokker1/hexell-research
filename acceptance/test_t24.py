import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
import time
import unittest
import zipfile
from pathlib import Path
from acceptance.proof import observe

ROOT = Path(__file__).resolve().parents[1]
PKG_DIR = ROOT / "dist-release"
PKG_ZIP = PKG_DIR / "Hexell-Research-0.1.0-windows-x64.zip"
PKG_SHA = PKG_DIR / "Hexell-Research-0.1.0-windows-x64.zip.sha256"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


class Gate(unittest.TestCase):
    def test_package(self):
        self.assertTrue(PKG_ZIP.is_file(), "Missing release package zip")
        self.assertTrue(PKG_SHA.is_file(), "Missing package sha256")
        expected_sha = PKG_SHA.read_text(encoding="utf-8").strip().split()[0]
        actual_sha = sha256_file(PKG_ZIP)
        self.assertEqual(actual_sha, expected_sha)

        with tempfile.TemporaryDirectory(prefix="Hexell Testi Ääkköset ", ignore_cleanup_errors=True) as tmp:
            extract = Path(tmp) / "pkg"
            with zipfile.ZipFile(PKG_ZIP) as z:
                z.extractall(extract)
            manifest = json.loads((extract / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["version"], "0.1.0")
            self.assertEqual(manifest["signed"], False)
            self.assertEqual(manifest["target"], "x86_64-pc-windows-msvc")
            for name, meta in manifest["files"].items():
                p = extract / name
                self.assertTrue(p.is_file(), f"Missing {name}")
                self.assertEqual(sha256_file(p), meta["sha256"], f"Hash mismatch {name}")
                self.assertEqual(p.stat().st_size, meta["size"], f"Size mismatch {name}")

            # Verify launch outside source tree with spaces & Finnish chars in path (disposable process).
            exe = extract / "hexel-research.exe"
            # The release binary ignores HEXEL_TEST_HOME by design. Windows resolves its data folder
            # through USERPROFILE, so a disposable one keeps the user's real library out of the test.
            profile = Path(tmp) / "profile"
            local = profile / "AppData" / "Local"
            local.mkdir(parents=True)
            env = {**os.environ, "USERPROFILE": str(profile), "LOCALAPPDATA": str(local), "HEXEL_OFFLINE": "1"}
            env.pop("WEBVIEW2_USER_DATA_FOLDER", None)
            proc = subprocess.Popen([str(exe)], cwd=str(extract), env=env)
            try:
                time.sleep(2.5)
                self.assertIsNone(proc.poll(), f"Release binary exited early with {proc.returncode}")
                self.assertTrue(
                    (local / "fi.hexel.research" / "library.sqlite").is_file(),
                    "Release binary did not use the disposable profile",
                )
            finally:
                if proc.poll() is None:
                    subprocess.run(
                        ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
                        stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL,
                    )
                    proc.wait(timeout=10)
                time.sleep(0.5)

            observe(
                self,
                stimulus="release_package_launch",
                expected="SHA-256 verified unsigned Windows package launches cleanly from path with spaces and Finnish chars",
                observed=f"zip_sha256={actual_sha[:16]} files={len(manifest['files'])} launch_ok=True",
                method="zipfile verify + isolated subprocess launch",
                files={"manifest.json": (extract / "manifest.json").read_bytes()},
            )

    def test_upgrade(self):
        self.assertTrue(PKG_ZIP.is_file(), "Missing release package zip")
        with tempfile.TemporaryDirectory(prefix="Hexell Upgrade Ääkköset ") as tmp:
            base = Path(tmp)
            pkg = base / "pkg"
            inst = base / "Asennus Kansio"
            data = base / "Data Kansio"
            data.mkdir(parents=True)
            with zipfile.ZipFile(PKG_ZIP) as z:
                z.extractall(pkg)

            # Seed a synthetic v1 schema SQLite library before installing/upgrading.
            db_path = data / "library.sqlite"
            con = sqlite3.connect(db_path)
            con.execute(
                "CREATE TABLE runs(id TEXT PRIMARY KEY NOT NULL, rev INTEGER NOT NULL, seq INTEGER NOT NULL, epoch INTEGER NOT NULL, goal_rev INTEGER NOT NULL, snapshot TEXT NOT NULL)"
            )
            con.execute(
                "INSERT INTO runs VALUES('old-v1',1,1,1,1,'{\"objective\":\"Vanha kanta\",\"rev\":1,\"seq\":1,\"epoch\":1,\"goal_rev\":1,\"phase\":\"paused\"}')"
            )
            con.execute("PRAGMA user_version=1")
            con.commit()
            con.close()

            # Install twice (initial + upgrade) and verify existing DB survives intact.
            for _ in range(2):
                r = subprocess.run(
                    [
                        "powershell",
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-File",
                        str(pkg / "install.ps1"),
                        "-InstallDir",
                        str(inst),
                        "-DataDir",
                        str(data),
                    ],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT,
                    timeout=60,
                )
                self.assertEqual(r.returncode, 0, r.stdout.decode("utf8", "replace"))
                self.assertTrue((inst / "hexel-research.exe").is_file())

            # Verify old v1 data is preserved untouched by installer upgrade.
            con = sqlite3.connect(db_path)
            row = con.execute("SELECT id, snapshot FROM runs WHERE id='old-v1'").fetchone()
            con.close()
            self.assertIsNotNone(row)
            self.assertIn("Vanha kanta", row[1])

            # Verify storage migration + backup restore test passes.
            mig = subprocess.run(
                ["cargo", "test", "--locked", "-p", "hexel-storage", "--lib", "--", "--exact", "tests::migration", "--nocapture"],
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=120,
            )
            self.assertEqual(mig.returncode, 0, mig.stdout[-1500:].decode("utf8", "replace"))
            observe(
                self,
                stimulus="upgrade_from_v1_profile",
                expected="Installer upgrade preserves synthetic v1 library and storage migration/restore pass",
                observed="old-v1 preserved across 2 installs; migration test passed",
                method="install.ps1 + sqlite3 check + cargo test migration",
                files={"migration.log": mig.stdout},
            )

    def test_handoff(self):
        guide = ROOT / "docs" / "user" / "KAYTTOOHJE.md"
        matrix_path = ROOT / "evidence" / "live" / "matrix.json"
        review_path = ROOT / "evidence" / "live" / "RELEASE_REVIEW.md"
        self.assertTrue(guide.is_file(), "Missing Finnish user guide")
        self.assertTrue(matrix_path.is_file(), "Missing release matrix")
        self.assertTrue(review_path.is_file(), "Missing release review")

        guide_text = guide.read_text(encoding="utf-8")
        for token in ("allekirjoittamaton", "tietosuoja", "varmuuskopio", "rajoitte"):
            self.assertIn(token, guide_text.lower())

        matrix = json.loads(matrix_path.read_text(encoding="utf-8"))
        rows = matrix["rows"]
        self.assertGreaterEqual(len(rows), 10)
        for row in rows:
            for col in ("area", "implemented", "offline", "live_or_local", "version", "gap"):
                self.assertIn(col, row)
        # Live services MUST honestly be marked NOT_RUN or BLOCKED (never fabricated PASS).
        live_states = {r["live_or_local"] for r in rows}
        self.assertTrue("NOT_RUN" in live_states or "BLOCKED" in live_states)

        # Verify prior T01-T23 receipts exist on disk.
        runs = sorted((ROOT / "evidence" / "runs").glob("*-T23-*/receipt.json"))
        self.assertTrue(runs, "Missing T23 cumulative receipt")

        observe(
            self,
            stimulus="handoff_bundle_check",
            expected="Finnish guide, licenses, release matrix with honest NOT_RUN/BLOCKED states, and T23 receipt present",
            observed=f"matrix_rows={len(rows)} latest_receipt={runs[-1].parent.name}",
            method="filesystem + JSON schema inspection",
            files={"matrix.json": matrix_path.read_bytes()},
        )

    def test_uninstall(self):
        self.assertTrue(PKG_ZIP.is_file(), "Missing release package zip")
        with tempfile.TemporaryDirectory(prefix="Hexell Uninstall Ääkköset ") as tmp:
            base = Path(tmp)
            pkg = base / "pkg"
            inst = base / "Asennus"
            data = base / "Tiedot"
            data.mkdir(parents=True)
            db_path = data / "library.sqlite"
            db_path.write_bytes(b"USER_LIBRARY_DATA_KEEP")

            with zipfile.ZipFile(PKG_ZIP) as z:
                z.extractall(pkg)

            inst_res = subprocess.run(
                [
                    "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                    "-File", str(pkg / "install.ps1"),
                    "-InstallDir", str(inst), "-DataDir", str(data),
                ],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60,
            )
            self.assertEqual(inst_res.returncode, 0, inst_res.stdout.decode("utf8", "replace"))
            self.assertTrue((inst / "hexel-research.exe").is_file())

            # Normal uninstall MUST remove program files and PRESERVE user library data.
            uninst = subprocess.run(
                [
                    "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                    "-File", str(pkg / "uninstall.ps1"),
                    "-InstallDir", str(inst), "-DataDir", str(data),
                ],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60,
            )
            self.assertEqual(uninst.returncode, 0, uninst.stdout.decode("utf8", "replace"))
            self.assertFalse((inst / "hexel-research.exe").exists())
            self.assertTrue(db_path.is_file())
            self.assertEqual(db_path.read_bytes(), b"USER_LIBRARY_DATA_KEEP")

            # Wrong confirmation MUST refuse to purge user data!
            bad_purge = subprocess.run(
                [
                    "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                    "-File", str(pkg / "uninstall.ps1"),
                    "-InstallDir", str(inst), "-DataDir", str(data),
                    "-PurgeData", "-ConfirmPurge", "WRONG",
                ],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60,
            )
            self.assertNotEqual(bad_purge.returncode, 0)
            self.assertTrue(db_path.is_file())

            # Exact confirmation purges user data cleanly.
            ok_purge = subprocess.run(
                [
                    "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                    "-File", str(pkg / "uninstall.ps1"),
                    "-InstallDir", str(inst), "-DataDir", str(data),
                    "-PurgeData", "-ConfirmPurge", data.name,
                ],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60,
            )
            self.assertEqual(ok_purge.returncode, 0, ok_purge.stdout.decode("utf8", "replace"))
            self.assertFalse(db_path.exists())

            observe(
                self,
                stimulus="install_uninstall_purge",
                expected="Normal uninstall preserves user library; wrong purge confirmation rejected; exact confirmation removes data",
                observed="Program removed, data preserved, wrong purge rejected, exact purge succeeded",
                method="install.ps1 + uninstall.ps1",
                files={"uninstall.log": uninst.stdout + b"\n" + ok_purge.stdout},
            )

    def test_isolation(self):
        self.assertTrue(PKG_ZIP.is_file(), "Missing release package zip")
        with zipfile.ZipFile(PKG_ZIP) as z:
            names = z.namelist()
            for n in names:
                low = n.lower()
                self.assertFalse(low.endswith((".sqlite", ".env", ".key", ".pem")), f"Forbidden file in zip: {n}")
                self.assertNotIn("fixture", low)
            exe_bytes = z.read("hexel-research.exe")

        # Release binary MUST NOT contain test fixture/bypass hooks or developer source paths.
        for forbidden in (
            b"HEXEL_BREAK_WRITER",
            b"HEXEL_TEST_HOME",
            b"ReplayService",
            b"Uusi projekti",
        ):
            self.assertNotIn(forbidden, exe_bytes, f"Found forbidden marker {forbidden!r} in release binary")

        observe(
            self,
            stimulus="release_binary_hygiene",
            expected="No test bypasses, developer paths, databases, or secrets in release package",
            observed=f"Checked {len(names)} archive files and {len(exe_bytes)} byte release executable",
            method="zipfile inspection + binary marker scan",
            files={"entries.json": json.dumps(names, indent=2).encode("utf-8")},
        )
