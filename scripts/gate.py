"""Local offline regression gate. Python 3.12+, no third-party packages."""
import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import uuid
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence" / "runs"
SKIP = {".git", ".venv", "node_modules", "target", "dist", "__pycache__", ".pytest_cache", ".cache", "coverage", ".vite"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(obj):
    return (json.dumps(obj, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()


def now():
    return dt.datetime.now(dt.timezone.utc).isoformat()


def plan():
    rows = json.loads((ROOT / "acceptance/gates.json").read_bytes())
    ids = [f"T{i:02d}" for i in range(1, 25)]
    if not isinstance(rows, list) or [r["id"] for r in rows] != ids:
        raise ValueError("Expected complete T01-T24 manifest")
    cards = ROOT / "tasks"
    if sorted(p.stem for p in cards.glob("T*.md")) != ids:
        raise ValueError("Missing or orphan task")
    road = (ROOT / "ROADMAP.md").read_text(encoding="utf-8")
    if re.findall(r"\(tasks/(T[0-9]+)\.md\)", road) != ids:
        raise ValueError("Roadmap does not follow manifest")
    for row in rows:
        key = row["id"]
        doc = (cards / (key + ".md")).read_text(encoding="utf-8")
        names = re.findall(r"^- `(test_[a-z0-9_]+)` — .+", doc, re.M)
        if (not names or names != row["tests"] or len(set(names)) != len(names)
                or not doc.startswith("# " + key + " · " + row["title"] + "\n")
                or f"[{key} · {row['title']}](tasks/{key}.md)" not in road):
            raise ValueError("Card mismatch " + key)
    if sum(len(r["tests"]) for r in rows) != 88:
        raise ValueError("Unexpected number of acceptance criteria")
    for doc in [*ROOT.glob("*.md"), *cards.glob("*.md"), *(ROOT/"docs").glob("*.md"), *(ROOT/"evidence").glob("*.md")]:
        if doc.name == "CURRENT.md":
            continue  # transient handoff may point to private receipts from another machine
        for link in re.findall(r"\]\(([^)]+)\)", doc.read_text(encoding="utf-8")):
            if not link.startswith(("https:", "http:", "#")) and not (doc.parent / link.split("#")[0]).is_file():
                raise ValueError("Broken reference " + doc.name + " " + link)
    for name in ("contracts/examples.json", "benchmarks/cases.json", "scripts/run_suite.py", "acceptance/proof.py"):
        if not (ROOT / name).is_file():
            raise ValueError("Missing input " + name)
    for folder in ("contracts", "benchmarks"):
        for file in (ROOT / folder).glob("*.json"):
            json.loads(file.read_bytes())
    return rows

def snapshot():
    files = {}
    for parent, dirs, names in os.walk(ROOT, onerror=fail):
        base = Path(parent)
        dirs[:] = [n for n in dirs if n not in SKIP and not (base == ROOT / "evidence" and n in {"runs", "live", "incomplete", "private"})]
        for n in dirs + names:
            p = base / n
            if p.is_symlink() or getattr(p, "is_junction", lambda: False)():
                raise ValueError("Linked input " + str(p))
        for n in names:
            p = base / n
            key = p.relative_to(ROOT).as_posix()
            if key == "CURRENT.md" or n.endswith((".pyc", ".pyo")) or (n.startswith(".env") and n != ".env.example"):
                continue
            with p.open("rb") as f:
                files[key] = hashlib.file_digest(f, "sha256").hexdigest()
    return files


def fail(error):
    raise error


def command(key):
    return [sys.executable, "-B", "scripts/run_suite.py", key]


def matches(row, path, code):
    if code != 0:
        return False
    result = path / (row["id"] + ".results.json")
    if not result.is_file():
        return False
    data = json.loads(result.read_bytes())
    module = "acceptance.test_" + row["id"].lower()
    required = {module + ".Gate." + name for name in row["tests"]}
    return (data["module"] == module and data["ok"] is True
            and data["executed"] == data["passed"]
            and len(data["executed"]) == len(set(data["executed"])) == data["count"]
            and required.issubset(data["passed"]))


def inventory(path):
    files = {}
    if path.is_symlink() or path.is_junction():
        raise ValueError("Linked run directory")
    for parent, dirs, names in os.walk(path, onerror=fail):
        for name in dirs + names:
            f = Path(parent) / name
            if f.is_symlink() or f.is_junction():
                raise ValueError("Linked evidence " + str(f))
            rel = f.relative_to(path).as_posix()
            if f.is_file() and rel not in {"receipt.json", "receipt.sha256"}:
                with f.open("rb") as stream:
                    files[rel] = hashlib.file_digest(stream, "sha256").hexdigest()
    return files

def observations(path, row, artifacts):
    key = row["id"]
    name = key + "/observations.json"
    if name not in artifacts:
        return "missing " + name
    try:
        data = json.loads((path / name).read_bytes())
        if set(data) != set(row["tests"]):
            return "Unexpected evidence fields for " + key
        for test in row["tests"]:
            entry = data[test]
            for field in ("input", "expected", "observed", "method"):
                if not isinstance(entry[field], str) or not entry[field].strip():
                    return "missing " + field + " for " + test
            refs = entry["artifacts"]
            if not isinstance(refs, list) or not refs:
                return "missing artifacts for " + test
            for ref in refs:
                if not isinstance(ref, str) or not ref.startswith(key + "/" + test + "/") or ref == name or ref not in artifacts:
                    return "bad artifact for " + test
                if (path / ref).stat().st_size == 0:
                    return "empty artifact for " + test
    except (ValueError, KeyError, TypeError, OSError) as exc:
        return "invalid " + name + " " + str(exc)
    return None


def record(rows, key, focus=False):
    ids = [row["id"] for row in rows]
    if key not in ids:
        raise ValueError("Unknown gate")
    history = (0, None) if focus else audit(rows)
    n = ids.index(key) + 1
    if not focus and n > history[0] + 1:
        raise ValueError("Complete the preceding gate first")
    if history[1] and history[1]["status"] == "FAIL" and n > max(history[0], ids.index(history[1]["id"])+1):
        raise ValueError("Repair last failure before advancing")
    files = snapshot()
    target = ROOT / "evidence" / "private" / "focus" if focus else OUT
    path = target / (dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%S%fZ") + "-" + key + "-" + uuid.uuid4().hex[:8])
    path.mkdir(parents=True)
    (path / "inputs.json").write_bytes(encode(files))
    data = {"schema": 2, "id": key, "kind": "focus" if focus else "offline", "started": now(),
            "inputs": digest(encode(files)), "checks": [], "status": "FAIL"}
    env = dict(os.environ, CARGO_NET_OFFLINE="true", NPM_CONFIG_OFFLINE="true", PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1", HEXEL_OFFLINE="1", HEXEL_EVIDENCE_DIR=str(path))
    for k in list(env):
        if re.search(r"API_?KEY|SECRET|TOKEN|PASSWORD|CREDENTIAL", k, re.I):
            del env[k]
    selected = rows[n-1:n] if focus else rows[:n]
    for row in selected:
        task = row["id"]
        (path / task).mkdir(exist_ok=True)
        cmd = command(task)
        print("Testing", task, flush=True)
        profile = tempfile.TemporaryDirectory(prefix="hexel-gate-")
        try:
            env["HEXEL_TEST_HOME"] = profile.name
            result = subprocess.run(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        finally:
            for attempt in range(10):
                try:
                    profile.cleanup()
                    break
                except OSError:
                    if attempt == 9:
                        raise
                    time.sleep(0.5)
        output = result.stdout.decode("utf-8", "replace").replace("\r\n", "\n")
        output = re.sub(r"(?i)(bearer\s+|sk-|api[_-]?key\s*[:=]\s*)[\w.+/=-]+", r"\1[REDACTED]", output)
        (path / (task + ".log")).write_bytes(output.encode())
        data["checks"].append({"id": task, "code": result.returncode, "command": cmd, "tests": row["tests"]})
        if not matches(row, path, result.returncode):
            data["reason"] = "Missing or failing test in " + task
            break
    else:
        if files == snapshot():
            data["status"] = "PASS"
        else:
            data["reason"] = "Inputs changed during verification"
    data["ended"] = now()
    data["artifacts"] = inventory(path)

    if data["status"] == "PASS":
        for row in selected:
            error = observations(path, row, data["artifacts"])
            if error:
                data.update(status="FAIL", reason=error)
                break
    payload = encode(data)
    (path / "receipt.json").write_bytes(payload)
    (path / "receipt.sha256").write_text(digest(payload), encoding="ascii")
    print(data["kind"], data["status"], path, data.get("reason", ""))
    return int(data["status"] != "PASS")


def audit(rows):
    highest, newest = 0, None
    ids = [r["id"] for r in rows]
    for path in sorted(OUT.iterdir() if OUT.exists() else []):
        if not path.is_dir():
            continue
        if not (path / "receipt.sha256").is_file():
            raise ValueError("Incomplete receipt; inspect and archive outside runs: " + path.name)
        raw = (path / "receipt.json").read_bytes()
        if digest(raw) != (path / "receipt.sha256").read_text(encoding="ascii").strip():
            raise ValueError("Receipt hash mismatch " + path.name)
        obj = json.loads(raw)
        n = ids.index(obj["id"]) + 1
        if (obj["schema"] != 2 or obj["kind"] != "offline" or obj["status"] not in {"PASS", "FAIL"}
                or obj["inputs"] != obj["artifacts"]["inputs.json"] or n > highest + 1):
            raise ValueError("Invalid receipt " + path.name)
        if inventory(path) != obj["artifacts"]:
            raise ValueError("Modified or unlisted artifacts " + path.name)

        if obj["status"] == "PASS":
            if [c["id"] for c in obj["checks"]] != ids[:n]:
                raise ValueError("Incomplete regression " + path.name)
            for check in obj["checks"]:
                key = check["id"]
                error = observations(path, check, obj["artifacts"])
                if error:
                    raise ValueError(error)
                log = key + ".log"
                if log not in obj["artifacts"] or not check["tests"] or not matches(check, path, check["code"]):
                    raise ValueError("Unverified " + key)
            highest = max(highest, n)
        newest = obj
    return highest, newest


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["status", "check", "run", "verify", "focus"])
    parser.add_argument("task", nargs="?")
    args = parser.parse_args()
    if args.action not in {"run", "focus"} and args.task:
        parser.error("task only allowed for run or focus")
    rows = plan()
    if args.action in {"run", "focus"}:
        return record(rows, args.task, args.action == "focus")
    if args.action == "check":
        print("PLAN OK", len(rows), "gates", sum(len(r["tests"]) for r in rows), "criteria")
        return 0
    highest, receipt = audit(rows)
    current = bool(receipt and receipt["status"] == "PASS" and receipt["id"] == rows[highest-1]["id"]
                   and receipt["inputs"] == digest(encode(snapshot()))
                   and [c["tests"] for c in receipt["checks"]] == [r["tests"] for r in rows[:highest]])
    print("OFFLINE history", highest, "/", len(rows), "current", current, "live NOT assessed")
    if receipt and receipt["status"] == "FAIL":
        print("Repair before advancing:", receipt["id"], "rerun", rows[max(highest, int(receipt["id"][1:]))-1]["id"])
    elif highest < len(rows):
        print("Next:", rows[highest]["id"], rows[highest]["title"])
    if receipt and not current:
        print("STALE/FAIL: inspect latest run", receipt["id"], receipt.get("reason", ""), "and rerun cumulative tests.")
    if highest == len(rows) and not current:
        print("Revalidate: python scripts/gate.py run T24")
    if highest == len(rows) and current:
        print("Offline complete. Review live evidence and release checklist separately.")
    return int(args.action == "verify" and not (current and highest == len(rows)))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, TypeError, KeyError, IndexError) as exc:
        print("INVALID:", exc, file=sys.stderr)
        sys.exit(2)
