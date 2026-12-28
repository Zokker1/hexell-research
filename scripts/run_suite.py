"""Run one acceptance module, report actual unittest events, never parse the console."""
import json
import os
from pathlib import Path
import sys
import unittest


class Result(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.executed = []
        self.passed = []

    def startTest(self, test):
        super().startTest(test)
        self.executed.append(test.id())

    def addSuccess(self, test):
        super().addSuccess(test)
        self.passed.append(test.id())


def main(key):
    root = Path(__file__).resolve().parents[1]
    sys.path.insert(0, str(root))
    module = "acceptance.test_" + key.lower()
    suite = unittest.defaultTestLoader.loadTestsFromName(module)
    result = unittest.TextTestRunner(verbosity=2, resultclass=Result).run(suite)
    ok = bool(result.testsRun and result.wasSuccessful() and not result.skipped
              and not result.expectedFailures and result.executed == result.passed)
    data = {"module": module, "executed": result.executed, "passed": result.passed,
            "count": result.testsRun, "ok": ok}
    path = Path(os.environ["HEXEL_EVIDENCE_DIR"]) / (key + ".results.json")
    with path.open("x", encoding="utf-8") as f:
        json.dump(data, f, sort_keys=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
