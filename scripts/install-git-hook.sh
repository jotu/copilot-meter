#!/usr/bin/env bash
# Install the mise pre-push hook without replacing an existing hook.
set -euo pipefail
cd "$(dirname "$0")/.."

hook="$(git rev-parse --git-path hooks/pre-push)"
if [ -e "$hook" ] || [ -L "$hook" ]; then
    if [ ! -x "$hook" ] || ! mise generate git-pre-commit --hook pre-push --task lint | cmp -s "$hook" -; then
        echo "Existing pre-push hook at $hook; not installing the mise lint hook." >&2
    fi
    exit 0
fi

mkdir -p "$(dirname "$hook")"
tmp="$(mktemp "${hook}.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
mise generate git-pre-commit --hook pre-push --task lint > "$tmp"
chmod +x "$tmp"
if ln "$tmp" "$hook" 2>/dev/null; then
    echo "Installed pre-push hook at $hook." >&2
else
    echo "Could not install pre-push hook at $hook; an existing hook was not replaced." >&2
    exit 1
fi
