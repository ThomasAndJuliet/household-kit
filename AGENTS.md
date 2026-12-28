# Before pushing

Run `scripts/preflight` from the workspace root on each branch tip you will
push, including after a rebase. Fix any failures and rerun it before pushing.
It checks formatting and both CI Clippy jobs, including the widgets' test
targets and optional features. Keep the toolchain pinned in `rust-toolchain.toml`.

Run the tests for the code you changed. See [Checks](README.md#checks) for
the commands and the widget dependencies.

On Neo, run native builds and tests from the worktree through `neo-dev`,
including `neo-dev scripts/preflight` and `neo-dev cargo test …`.
