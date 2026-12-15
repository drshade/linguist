#!/usr/bin/env bash
set -euo pipefail

# Fetch the upstream github-linguist definitions as a consistent snapshot of a
# single upstream commit. That commit's SHA is recorded in UPSTREAM_COMMIT so
# tests/pull-samples.sh can fetch the matching samples — definitions and
# samples must always come from the same upstream commit (see MAINTAINING.md).
#
# Usage: pull-new.sh [SHA]
#
# Without an argument the snapshot is upstream HEAD (what the sync workflow
# does). Pass the SHA already in UPSTREAM_COMMIT to re-fetch the current
# snapshot, for example after adding a file to the list below:
#
#   bash definitions/pull-new.sh "$(cat definitions/UPSTREAM_COMMIT)"

cd "$(dirname "$0")"

UPSTREAM=https://github.com/github-linguist/linguist
SHA=${1:-$(git ls-remote "$UPSTREAM.git" HEAD | cut -f1)}
echo "Upstream github-linguist commit: $SHA"

RAW="https://raw.githubusercontent.com/github-linguist/linguist/$SHA/lib/linguist"
curl -fsSL "$RAW/documentation.yml" -o documentation.yml
curl -fsSL "$RAW/languages.yml" -o languages.yml
curl -fsSL "$RAW/heuristics.yml" -o heuristics.yml
curl -fsSL "$RAW/vendor.yml" -o vendor.yml
curl -fsSL "$RAW/popular.yml" -o popular.yml

echo "$SHA" > UPSTREAM_COMMIT
