"""Run the same non-mutating checks locally and in CI."""

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main():
    python = sys.executable
    checks = [
        [python, "-m", "ruff", "format", "--check", "."],
        [python, "-m", "ruff", "check", "."],
        [python, "-m", "ty", "check", "--error-on-warning", "--error", "deprecated"],
        [python, "-m", "unittest", "discover", "-s", "tests", "-v"],
        ["./bin/harness", "--json", "doctor"],
        ["git", "diff", "--check", "HEAD"],
    ]
    env = dict(os.environ, HARNESS_PYTHON=python, PYTHONWARNINGS="error::DeprecationWarning")
    for command in checks:
        print("+", *command, flush=True)
        result = subprocess.run(command, cwd=ROOT, env=env)
        if result.returncode:
            return result.returncode
    return 0


if __name__ == "__main__":
    sys.exit(main())
