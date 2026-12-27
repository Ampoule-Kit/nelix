#!/usr/bin/env bash
# Downloads the sources of all grammars. They come from several sites, and one that is down for a
# while shouldn't fail a release. What already arrived is kept, so only the rest is tried again.
set -euo pipefail

attempts=8
pause=${PAUSE:-120}

# On its own, so that a mistake in the code fails at once.
cargo build --locked --package nelix-loader --bin nlx-loader

for ((attempt = 1; attempt < attempts; attempt++)); do
    if cargo run --locked --package nelix-loader --bin nlx-loader; then
        exit
    fi
    echo "::warning::Some grammars could not be downloaded. Trying again in $pause seconds"
    sleep "$pause"
done
cargo run --locked --package nelix-loader --bin nlx-loader
