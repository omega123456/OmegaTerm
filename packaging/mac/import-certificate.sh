#!/bin/bash
set -euo pipefail

name='omegaTerm Local Code Signing'
keychain="$RUNNER_TEMP/omegaterm-signing.keychain-db"
certificate="$RUNNER_TEMP/certificate.p12"
public_part="$RUNNER_TEMP/certificate.pem"

: "${APPLE_CERTIFICATE:?The secret APPLE_CERTIFICATE is missing}"
: "${APPLE_CERTIFICATE_PASSWORD:?The secret APPLE_CERTIFICATE_PASSWORD is missing}"
: "${KEYCHAIN_PASSWORD:?The secret KEYCHAIN_PASSWORD is missing}"

printf '%s' "$APPLE_CERTIFICATE" | openssl base64 -d -A -out "$certificate"
security create-keychain -p "$KEYCHAIN_PASSWORD" "$keychain"
security set-keychain-settings -t 3600 -u "$keychain"
security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$keychain"
security import "$certificate" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$KEYCHAIN_PASSWORD" "$keychain" > /dev/null
security list-keychains -d user -s "$keychain" login.keychain-db
security find-certificate -c "$name" -p "$keychain" > "$public_part"
sudo security add-trusted-cert -d -r trustRoot -p codeSign -k /Library/Keychains/System.keychain "$public_part"
rm "$certificate"
security find-identity -v -p codesigning "$keychain"
