#!/usr/bin/env bash
# Build a release binary, assemble "Copilot Meter.app", sign it, and start it at login.
#
#   bash scripts/install.sh              install (or update) and start
#   bash scripts/install.sh --uninstall  stop, and remove the app and the login item
#
# Environment:
#   CODESIGN_IDENTITY  name of a code-signing certificate in your login keychain (see README).
#                      Default "-" is ad-hoc signing: it works, but macOS treats every rebuild as
#                      a new app, so the Keychain asks about the token again after each update.
#   APPS_DIR           where the .app goes            (default ~/Applications)
#   AGENTS_DIR         where the LaunchAgent goes     (default ~/Library/LaunchAgents)
#   SKIP_LAUNCHCTL=1   don't touch launchd or running processes (for testing the assembly)
set -euo pipefail
cd "$(dirname "$0")/.."

IDENTITY="${CODESIGN_IDENTITY:--}"
APPS_DIR="${APPS_DIR:-$HOME/Applications}"
AGENTS_DIR="${AGENTS_DIR:-$HOME/Library/LaunchAgents}"
LABEL="dev.jotu.copilot-meter"
APP="$APPS_DIR/Copilot Meter.app"
PLIST="$AGENTS_DIR/$LABEL.plist"
DOMAIN="gui/$(id -u)"

stop_running() {
    [ "${SKIP_LAUNCHCTL:-0}" = 1 ] && return 0
    launchctl bootout "$DOMAIN/$LABEL" 2>/dev/null || true
    pkill -x copilot-meter 2>/dev/null || true
}

if [ "${1:-}" = "--uninstall" ]; then
    stop_running
    rm -f "$PLIST"
    rm -rf "$APP"
    echo "Removed $APP and $PLIST."
    echo "Your data and token are untouched (~/Library/Application Support/copilot-meter, Keychain)."
    exit 0
fi

VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"

echo "==> Building release binary"
cargo build --release

echo "==> Assembling $APP"
stop_running
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$AGENTS_DIR"
cp target/release/copilot-meter "$APP/Contents/MacOS/copilot-meter"
sed "s/__VERSION__/$VERSION/g" packaging/Info.plist > "$APP/Contents/Info.plist"

echo "==> Signing (identity: $IDENTITY)"
codesign --force --sign "$IDENTITY" --identifier "$LABEL" "$APP"
codesign --verify --strict "$APP"
if [ "$IDENTITY" = "-" ]; then
    echo "    note: ad-hoc signature. Set CODESIGN_IDENTITY to keep Keychain approvals across updates."
fi

echo "==> Installing login item $PLIST"
sed "s|__APP__|$APP|g" packaging/dev.jotu.copilot-meter.plist > "$PLIST"
plutil -lint "$PLIST" >/dev/null

if [ "${SKIP_LAUNCHCTL:-0}" != 1 ]; then
    launchctl bootstrap "$DOMAIN" "$PLIST"
    echo "==> Started. If macOS asks to let Copilot Meter use its Keychain item, choose Always Allow."
fi
echo "Done."
