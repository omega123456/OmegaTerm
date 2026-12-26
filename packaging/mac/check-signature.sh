#!/bin/bash
set -euo pipefail

app="$1"
fingerprint_file="$(dirname "$0")/certificate-sha1.txt"

if [ ! -s "$fingerprint_file" ]; then
  echo "$fingerprint_file is missing. It must hold the SHA-1 fingerprint of the signing certificate"
  exit 1
fi
fingerprint="$(tr -d ':[:space:]' < "$fingerprint_file" | tr '[:upper:]' '[:lower:]')"

check_signer() {
  requirement="$(codesign --display --requirements - "$1" 2>&1)"
  if ! grep -qi "certificate \(leaf\|root\) = H\"$fingerprint\"" <<< "$requirement"; then
    echo "$1 was signed with a different certificate:"
    echo "$requirement"
    exit 1
  fi
}

unexpected="$(find "$app" ! -type f ! -type d)"
if [ -n "$unexpected" ]; then
  echo "$app may hold only files and folders, because updates as administrator refuse anything else:"
  echo "$unexpected"
  exit 1
fi

codesign --verify --deep --strict "$app"
check_signer "$app"
check_signer "$app/Contents/Resources/runtime/mac/fish"
echo "Both programs were signed with the expected certificate"
