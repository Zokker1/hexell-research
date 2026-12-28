"""Receipt adapter for a single sequential unittest module. No automatic assertions."""
import json
import os
from pathlib import Path
import re
import tempfile


def observe(case, *, stimulus, expected, observed, method, files):
    """Call after assertions, once per test. files maps short filenames to bytes."""
    _, module, cls, test = case.id().split(".")
    if not re.fullmatch(r"test_t[0-9]{2}", module) or cls != "Gate":
        raise ValueError("Expected acceptance.test_tNN.Gate")
    if not files or not all(isinstance(s, str) and s.strip() for s in (stimulus, expected, observed, method)):
        raise ValueError("Provide input, expectation, actual result, method and raw evidence")
    if "HEXEL_EVIDENCE_DIR" not in os.environ:
        return  # focused unittest, no official receipt
    root = Path(os.environ["HEXEL_EVIDENCE_DIR"])
    folder = root / module[5:].upper()
    target = folder / "observations.json"
    records = json.loads(target.read_bytes()) if target.exists() else {}
    if test in records:
        raise ValueError("Duplicate observation for " + test)
    refs = []
    dest = folder / test
    dest.mkdir()
    for name, content in files.items():
        if not re.fullmatch(r"[a-zA-Z0-9_-]+(?:\.[a-zA-Z0-9_-]+)*", name) or not isinstance(content, bytes) or not content:
            raise ValueError("Expected a plain filename and nonempty bytes")
        file = dest / name
        with file.open("xb") as f:
            f.write(content)
        refs.append(file.relative_to(root).as_posix())
    records[test] = dict(input=stimulus, expected=expected, observed=observed, method=method, artifacts=refs)
    with tempfile.NamedTemporaryFile("w", dir=folder, delete=False, encoding="utf-8") as f:
        json.dump(records, f, ensure_ascii=False, indent=2)
    Path(f.name).replace(target)
