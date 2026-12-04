# Contributing

This is a for-fun project made with Genie. There is no roadmap and no support plan, so **forking
is the best way to get what you want**. Small bug-fix pull requests are welcome but may be
answered slowly or not at all. Issues are turned off, so for a bigger change just fork.

## Development

The project pins its Rust toolchain in [`mise.toml`](mise.toml). With
[mise](https://mise.jdx.dev/) installed, run `mise install` from the repository root, then
activate mise in your shell or prefix the commands below with `mise exec --`. A matching Rust
toolchain installed separately also works. macOS and Xcode command line tools are still required.

```sh
cargo test                    # pure-logic tests
cargo clippy --all-targets
cargo fmt
cargo run                     # debug build of the menubar app
```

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
