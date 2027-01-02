# Contributing

Use Rust 1.89 or newer on macOS or Linux. Install a C compiler for bundled SQLite and Git for the worktree tests. The launcher builds the release binary on first use. After source changes, run `cargo build --locked --release --bin harness` to refresh the launcher target or use `cargo run --locked --bin harness --` for a development build. Cargo needs access to the locked dependencies or a populated local cache.

```sh
./bin/harness --help
./bin/harness doctor
cargo test --locked --all-features
```

## Verification

Run the same checks as CI with the stable Rust toolchain.

```sh
rustup toolchain install stable --profile minimal --component rustfmt,clippy
rustup run stable ./scripts/check.sh
```

The script checks formatting, Clippy warnings, deprecated API usage, package references, the test suite, doctor and local diff whitespace. It does not rewrite sources. Process supervision tests need access to `ps` on the test machine. CI runs these checks on macOS and Ubuntu for pull requests, pushes to `main` and version tags. A separate Ubuntu job checks all targets against Rust 1.89.

Tests use temporary homes and data roots. The `fixtures` feature builds an inert provider executable for managed execution tests. Keep it enabled for verification of delegation, authority, cancellation, budgets and recovery. The default build excludes it. The suite never calls real models or requires provider credentials. Keep real provider smoke checks minimal and explicitly separate from this suite.

Keep source modules focused on their contracts. Human context remains Markdown; operational state remains SQLite. Preserve unknown user configuration fields and detect concurrent record updates. Add tests for meaningful behavior or critical invariants, not for implementation wording.

Product documentation belongs in `docs/`; process guidance belongs in `skills/`. Update only the affected guides and references. Internal plans and execution notes belong in a Harness environment outside this repository. Use Conventional Commit titles and the verified contributor identity; do not add automatic coauthor or generated-by attribution.

Before changing plugin packaging, validate both manifests against their supported host and verify the marketplace installation from an isolated configuration. Provider adapters must preserve native permissions and clearly report unsupported capabilities.

## Releases

Harness is released as one plugin package. Use SemVer. While pre-1.0, increment the minor version for new public capabilities or incompatible changes, and the patch version for compatible corrections. Describe compatibility and migration needs explicitly. Keep the version in both plugin manifests, Cargo metadata, the lockfile and runtime output aligned.

A published delivery includes the validated source commit, its `vX.Y.Z` tag, a GitHub Release with useful notes, and both marketplace catalogs pointing to that tag. Multiple PRs may compose a release. Preserve published tags and package contents when completing missing release metadata.

Verify the actual marketplace installation. When the user asked for local activation or the authorized delivery requires it, refresh each installed host, rerun setup, and verify its package and hooks as described in [installation](docs/installation.md#updates). Preserve versions still used by active executions. Report any session restart still required; clean integrated temporary branches and worktrees while retaining release history.
