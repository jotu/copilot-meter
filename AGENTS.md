# Agent guidance

- Read `CONTRIBUTING.md` before changing or testing the project.
- The app targets macOS; its UI and Keychain integration require macOS to verify.
- Run `mise run check` for formatting, Clippy and tests.
- Keep tests independent of the network and Keychain. Use fixtures and the fake
  `UsageApi`; never commit tokens or real account data.
- The pre-push hook checks the working tree, which may differ from pushed commits.
