# copilot-meter

[![CI](https://github.com/jotu/copilot-meter/actions/workflows/ci.yml/badge.svg)](https://github.com/jotu/copilot-meter/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

> **Just a fun project.** Built for fun together with Genie, an AI coding assistant, to scratch
> my own itch. Use it, clone it, fork it, change it, as is. **No support, roadmap, or releases are
> planned**, and pull requests may go unanswered. Issues are turned off. See [Status](#status).

A macOS menubar app that shows how much of your monthly GitHub Copilot **AI credit** allowance
you have left, and whether you are ahead of or behind an even pace.

- **Menubar:** a ring showing the share used, then `remaining/allowance`, e.g. `6684/7000`.
  `▲` means you are above the even-pace line, `⚠` means the data is stale (last poll failed),
  `?` means nothing has been fetched yet, `⛔` means GitHub rejected the token.
- **Click it** for a popover with **Today / Week / Month** tabs. Each plots a blue *plan* line
  (the allowance spread evenly over the month) and a green *used* line that turns red wherever it is
  above plan. The Month tab adds a dashed projection to month end (from day 4). Below the chart:
  used, plan-now and projection, plus a per-model breakdown for the selected period.
- **Right-click** for *Refresh now* and *Quit*. Esc, a click elsewhere, or a second click on the
  menubar item closes the popover.

![Menubar ring and remaining credits](docs/screenshots/menubar.png)

<p>
  <img src="docs/screenshots/today.png" width="32%" alt="Today tab">
  <img src="docs/screenshots/week.png" width="32%" alt="Week tab">
  <img src="docs/screenshots/month.png" width="32%" alt="Month tab with projection">
</p>

Everything is UTC: the allowance resets on the 1st at 00:00 UTC with no rollover, and days and
months are bucketed in UTC. Only the Today tab's hour labels use your local time.

## Requirements

- macOS 12+, Xcode command line tools, and a Rust toolchain. The pinned toolchain can be
  installed with [mise](https://mise.jdx.dev/); see [Development](#development).
- A GitHub account with Copilot. The default allowance is 7,000 credits (Pro+); change it in the
  config (below) for other plans.
- A **fine-grained personal access token** with the read-only account permission **Plan**
  (Settings → Developer settings → Personal access tokens → Fine-grained tokens → Account
  permissions → Plan: Read-only). It needs no repository access.

## Install

```sh
bash scripts/install.sh
```

This builds a release binary, assembles `~/Applications/Copilot Meter.app` (no Dock icon, no
Cmd-Tab entry), signs it, and installs a LaunchAgent so it starts at login. Run it again to update.
`bash scripts/install.sh --uninstall` removes the app and the login item; your data and token stay.

Then store your token, either from the terminal:

```sh
"$HOME/Applications/Copilot Meter.app/Contents/MacOS/copilot-meter" set-token
```

or just click the menubar item: with no token it shows a password field. The token goes in the
macOS Keychain (service `copilot-meter`, account `github-pat`). It is never written to disk by this
app, never logged, and only sent to `api.github.com`.

The first time the app reads the token, macOS asks whether to allow it. Choose **Always Allow**.

### Keeping Keychain approval across updates (recommended)

With the default ad-hoc signature, macOS sees every rebuild as a different app and asks about the
Keychain item again. Sign with a stable certificate instead:

1. Open **Keychain Access** → menu **Keychain Access → Certificate Assistant → Create a
   Certificate…**
2. Name: `Copilot Meter Dev`, Identity Type: **Self Signed Root**, Certificate Type: **Code
   Signing**. Create it.
3. Install with `CODESIGN_IDENTITY="Copilot Meter Dev" bash scripts/install.sh`.

Approve the Keychain prompt once more after that first signed install. Later updates won't ask.

## Configuration

Settings live in `~/Library/Application Support/copilot-meter/config.json`, outside this repo.
The app creates it with defaults on first run. To set it up yourself, **copy the template
[`config.example.json`](config.example.json) and edit it**:

```sh
mkdir -p "$HOME/Library/Application Support/copilot-meter"
cp config.example.json "$HOME/Library/Application Support/copilot-meter/config.json"
```

| Setting | Meaning |
| --- | --- |
| `monthly_allowance_credits` | AI credits included in your Copilot plan per month. Default `7000` (Pro+). |

Restart the app after editing it.

**Secrets:** the config holds no secrets. Your GitHub token is never put in a file: it goes in the
macOS Keychain (see Install). `.gitignore` also blocks key files, databases, local env files and a
local `config.json`, so a stray copy won't be committed.

## How it works

One background thread polls the GitHub billing API
(`GET /users/{login}/settings/billing/premium_request/usage`) at startup, every 5 minutes, and on
*Refresh now*. The UI thread does no I/O. Results are kept in a local SQLite database,
`~/Library/Application Support/copilot-meter/data.sqlite`:

- one row per day, with its per-model credits. Days at least two days old are final and never
  refetched; yesterday and today always are;
- a month-to-date snapshot after every successful poll, which gives the Today chart its shape.

If a poll fails, the last known numbers stay on screen, marked stale.

## Command line

```sh
copilot-meter                 # run the menubar app
copilot-meter set-token       # store a token in the Keychain (hidden prompt)
copilot-meter poll            # one refresh against the real API; prints month-to-date credits
copilot-meter fetch [file]    # per-day totals; with a file, saves a scrubbed fixture
```

## Development

Install the pinned Rust toolchain with `mise install` from the repository root, then use:

```sh
mise run build                # debug build
mise run test                 # pure-logic tests
mise run lint                 # formatting check and Clippy
mise run check                # formatting, Clippy and tests (as in CI)
mise run db                   # inspect the app database read-only
mise run install-app          # build, sign and install the app and login item
mise exec -- cargo run        # run the debug app
```

`install-app` starts the app and installs a LaunchAgent; see [Install](#install). A matching Rust
toolchain installed separately also works. With mise activated and the project config trusted, a
pre-push lint hook is installed automatically; see [CONTRIBUTING.md](CONTRIBUTING.md) for details.
The database task uses macOS's `sqlite3` and requires the app to have created its database. Its
path is configured as `COPILOT_METER_DB` in `mise.toml`; this does not change the app's database
location.

The logic lives in the library (`src/*.rs`) and is tested at a few seams: `usage` (API parsing),
`refresh` (caching and errors, against a fake `UsageApi`), `store`, `chart`, `view` (text,
headers, projection, model shares), and `icon`. `src/ui.rs`, `src/github.rs` and the token and
config glue are verified by running the app.

## Status

This is a hobby project, written with AI assistance and reviewed only as far as I needed it to work
on my own Mac.

- **As is.** It is tested on one machine (Apple Silicon, one Copilot Pro+ account). Other plans,
  displays and macOS versions may not work.
- **GitHub's billing API may change.** The endpoint and its AI-credit units are recent and could
  change without notice, which would break the app.
- **No support.** Issues and the wiki are turned off. Forking is the best way to get changes.
- **Not affiliated with GitHub or Microsoft.** "GitHub" and "Copilot" are their trademarks.

See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md). Licensed under the
[MIT License](LICENSE).
