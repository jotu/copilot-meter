# Contributing

This is a for-fun project made with Genie. There is no roadmap and no support plan, so **forking
is the best way to get what you want**. Small bug-fix pull requests are welcome but may be
answered slowly or not at all. Issues are turned off, so for a bigger change just fork.

## Development

The project pins its Rust toolchain in [`mise.toml`](mise.toml). With
[mise](https://mise.jdx.dev/) installed, run `mise install` from the repository root, then:

```sh
mise run build                # debug build
mise run test                 # pure-logic tests
mise run lint                 # formatting check and Clippy
mise run check                # formatting, Clippy and tests (as in CI)
mise run db                   # inspect the app database read-only
mise run install-app          # build, sign and install the app and login item
mise exec -- cargo run        # debug build of the menubar app
```

`install-app` starts the app and installs a LaunchAgent; see the README's Install section. A
matching Rust toolchain installed separately also works with the equivalent Cargo commands. macOS
and Xcode command line tools are still required. The database task uses macOS's `sqlite3` and
requires the app to have created its database. Its path is configured as `COPILOT_METER_DB` in
`mise.toml` and does not change the app's database location.

### Pre-push hook

When you enter the project in a mise-activated shell and trust its configuration, mise installs a
pre-push hook automatically. It checks formatting and runs Clippy before pushes to any remote. The
hook checks the current working tree, which may differ from the commits being pushed. A failed
check blocks the push; run `cargo fmt` to fix formatting.

Git hooks are local and may be shared across worktrees. An existing `pre-push` hook is never
replaced or chained; a warning is shown instead. Automatic installation requires mise shell
activation and config trust; the hook itself requires mise and the pinned Rust toolchain. In other
worktrees, the hook also requires the `lint` task to be present.

- Logic lives in the library (`src/*.rs`) and is tested at a few seams; see the README. UI glue
  (`src/ui.rs`, `src/github.rs`, token and config) is checked by running the app.
- Keep tests free of network and Keychain access. Use `tests/fixtures/` and the fake `UsageApi`.
- Never commit tokens, real account data or unscrubbed API responses.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/),
  e.g. `fix: handle a month with no usage`.

By contributing you agree that your work is licensed under the [MIT License](LICENSE).

## Secrets

Nothing secret belongs in this repo. The token lives in the macOS Keychain. `.gitignore` blocks
key files, databases, local env files and a local `config.json`. Before committing, check
`git status` and `git diff --staged`. If you ever commit a token, revoke it right away.
