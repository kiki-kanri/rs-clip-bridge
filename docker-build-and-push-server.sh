#!/usr/bin/env bash

set -euo pipefail
shopt -s inherit_errexit

SCRIPT_DIR="$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

# Without the cache, the image gets the latest system packages.
docker buildx build \
    -f ./crates/rs-clip-bridge-server/Dockerfile \
    -t 'kikikanri/rs-clip-bridge-server:latest' \
    --builder multi-platforms \
    --no-cache \
    --platform 'linux/amd64,linux/arm64' \
    --pull \
    --push \
    .
