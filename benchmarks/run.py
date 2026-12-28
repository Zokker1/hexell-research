"""Offline benchmark & evaluation runner for Hexell Research (T23).

Live paid runs are strictly disabled unless the user explicitly passes `--live --allow-paid`.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description="Hexell Research benchmark runner")
    parser.add_argument("--live", action="store_true", help="Request live paid run (requires --allow-paid)")
    parser.add_argument("--allow-paid", action="store_true", help="Explicitly authorize paid provider calls")
    args = parser.parse_args()

    if args.live:
        if not args.allow_paid:
            print("BLOCKED: live benchmark requires explicit --allow-paid authorization.", file=sys.stderr)
            return 2
        print("Live benchmark is not automated in offline CI. Configure provider keys in Windows Credential Manager.")
        return 2

    cases = json.loads((ROOT / "benchmarks" / "cases.json").read_text(encoding="utf-8"))
    print(f"Loaded {len(cases)} frozen benchmark cases (evaluator rubric isolated from model prompts).")
    cmd = ["cargo", "test", "--locked", "-p", "hexel-engine", "--lib", "--", "eval", "--nocapture"]
    return subprocess.run(cmd, cwd=ROOT).returncode


if __name__ == "__main__":
    sys.exit(main())
