#!/usr/bin/env bash

set -euo pipefail
shopt -s inherit_errexit

SCRIPT_DIR="$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

# Before run.sh, which would leave files owned by root in the repository.
if [[ "${EUID}" == 0 && -n "${SUDO_USER:-}" ]]; then
    printf '請勿使用 sudo，程式僅安裝給目前的使用者。\n' >&2
    exit 1
fi

exec "${SCRIPT_DIR}/scripts/kit/run.sh" "${SCRIPT_DIR}/scripts/setup-client.ts" "$@"
