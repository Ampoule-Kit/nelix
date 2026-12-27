#!/usr/bin/env bash
# Publishes the release files on GitHub, all or none. Safe to run again.
# Usage: VERSION=<version> publish-github.sh <directory from 'cargo xtask release-files'>
set -euo pipefail
cd "$1"

# Prints true for a draft, false for a public release, and nothing if there is none.
draft=$(gh release list --limit 1000 --json tagName,isDraft \
    --jq ".[] | select(.tagName == \"$VERSION\") | .isDraft")

if [[ $draft == false ]]; then
    echo "$VERSION is already public. Its files stay as they are."
    exit
fi

# A draft is what is left of a run that failed.
if [[ $draft == true ]]; then
    gh release delete "$VERSION" --yes
fi

mapfile -t files < <(find . -maxdepth 1 -type f ! -name notes.md)
gh release create "$VERSION" --draft --verify-tag --title "Nelix $VERSION" \
    --notes-file notes.md "${files[@]}"

# Nobody sees the draft until every file arrived intact.
uploaded=$(mktemp -d)
gh release download "$VERSION" --dir "$uploaded"
(cd "$uploaded" && sha256sum --check --strict "$OLDPWD/SHA256SUMS")
gh release edit "$VERSION" --draft=false
echo "Published $VERSION"
