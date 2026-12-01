#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUNTIME_DIR="${SCRIPT_DIR}/.runtime"
mkdir -p "${RUNTIME_DIR}"

if [[ ! -f "${RUNTIME_DIR}/id_ed25519" ]]; then
  echo "Generating Ed25519 test key (no passphrase)..."
  ssh-keygen -t ed25519 -N "" -C "termpulse-test-ed25519" -f "${RUNTIME_DIR}/id_ed25519" >/dev/null
fi

if [[ ! -f "${RUNTIME_DIR}/id_ed25519_enc" ]]; then
  echo "Generating encrypted Ed25519 test key (passphrase: keypass)..."
  ssh-keygen -t ed25519 -N "keypass" -C "termpulse-test-ed25519-enc" -f "${RUNTIME_DIR}/id_ed25519_enc" >/dev/null
fi

if [[ ! -f "${RUNTIME_DIR}/id_rsa" ]]; then
  echo "Generating RSA-3072 test key (no passphrase)..."
  ssh-keygen -t rsa -b 3072 -N "" -C "termpulse-test-rsa" -f "${RUNTIME_DIR}/id_rsa" >/dev/null
fi

echo "Test keys ready in ${RUNTIME_DIR}"
ls -la "${RUNTIME_DIR}"
