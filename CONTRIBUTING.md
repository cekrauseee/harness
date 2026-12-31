# Contributing

Use Python 3.11+ on macOS or Linux. The checkout runs directly.

```sh
./bin/harness --help
./bin/harness doctor
python3 -m unittest discover -s tests -v
```

Select a maintained interpreter with `HARNESS_PYTHON` for the launcher when needed. Run the tests with that interpreter as well. No package dependencies or provider credentials are required for the deterministic test suite.

## Verification

Run the same checks as CI in a virtual environment. Only development checks require Ruff and ty.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r scripts/check-requirements.txt
.venv/bin/python scripts/check.py
```

The command checks formatting, lint, types, deprecated API usage, package references, the test suite, doctor and local diff whitespace. It does not rewrite sources. Process supervision tests need access to `ps` on the test machine. CI checks pull requests, pushes to `main` and version tags on macOS and Ubuntu with Python 3.11 and 3.14.

Tests use temporary data roots and fake provider executables. They exercise observable CLI flows and critical concurrency, authority, cancellation, budget, and recovery contracts. They do not call real models. Keep real provider smoke checks minimal and explicitly separate from this suite.

Keep source modules focused on their contracts. Human context remains Markdown; operational state remains SQLite. Preserve unknown user configuration fields and detect concurrent record updates. Add tests for meaningful behavior or critical invariants, not for implementation wording.

Product documentation belongs in `docs/`; process guidance belongs in `skills/`. Update only the affected guides and references. Internal plans and execution notes belong in a Harness environment outside this repository. Use Conventional Commit titles and the verified contributor identity; do not add automatic coauthor or generated-by attribution.

Before changing plugin packaging, validate both manifests against their supported host and verify the marketplace installation from an isolated configuration. Provider adapters must preserve native permissions and clearly report unsupported capabilities.

## Releases

Harness is released as one plugin package. Use SemVer; while pre-1.0, increment the minor version for new public capabilities or incompatible changes, and the patch version for compatible corrections. Describe compatibility and migration needs explicitly. Keep the version in both plugin manifests, Python package metadata, and runtime output aligned.

A published delivery includes the validated source commit, its `vX.Y.Z` tag, a GitHub Release with useful notes, and both marketplace catalogs pointing to that tag. Multiple PRs may compose a release. Preserve published tags and package contents when completing missing release metadata.

Verify the actual marketplace installation. When local activation is part of the delivery, refresh each installed host, rerun setup, and verify its package and hooks as described in [installation](docs/installation.md#updates). Preserve versions still used by active executions. Report any session restart still required; clean integrated temporary branches and worktrees while retaining release history.
