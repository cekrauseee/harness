"""Run the package directly from an installed plugin, without pip."""

import sys
from pathlib import Path


def dispatch():
    if sys.version_info < (3, 11):
        print("Harness requires Python 3.11 or newer. Check HARNESS_PYTHON.", file=sys.stderr)
        return 2
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))

    # Installed hooks run on every tool call. Skip construction of the full CLI.
    if (
        sys.argv[1:3] == ["hook", "--host"]
        and len(sys.argv) == 4
        and sys.argv[3] in ("codex", "claude")
    ):
        from harness.config import Home
        from harness.hooks import run_hook

        return run_hook(Home(), sys.argv[3])

    from harness.cli import main

    return main()


raise SystemExit(dispatch())
