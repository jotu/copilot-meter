# Security

This is a hobby project with no security support or guaranteed response time.

What it handles: a GitHub fine-grained token with the read-only **Plan** permission, stored in the
macOS Keychain, and sent only to `api.github.com`. It stores per-day usage in a local SQLite file.

If you find a vulnerability, please report it privately through GitHub's "Report a vulnerability"
feature on this repository, and do not post it publicly. A fix is not guaranteed. Always use a
token with the minimum permission, and revoke it if in doubt.
