#!/usr/bin/env bash
# Makes an HTTPS certificate so tablets can use Pult as a secure site (wake
# lock, Add to Home Screen / install). Then start pultd with it:
#
#   scripts/make-cert.sh 192.168.1.20 pult.local
#   ./dev.sh -- --tls-cert certs/pult.pem --tls-key certs/pult-key.pem
#   open https://192.168.1.20:7443 on the tablet
#
# With mkcert installed (recommended) the certificate is signed by a local CA;
# install that CA on each tablet once (mkcert -CAROOT shows rootCA.pem; on
# iPad: AirDrop it, install the profile, then turn on full trust in
# Settings > General > About > Certificate Trust Settings).
# Without mkcert it makes a self-signed certificate with openssl, which each
# device has to accept or trust the same way.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p certs
names=(localhost 127.0.0.1 "$@")

if command -v mkcert >/dev/null; then
  mkcert -cert-file certs/pult.pem -key-file certs/pult-key.pem "${names[@]}"
else
  san=""
  for n in "${names[@]}"; do
    if [[ "$n" =~ ^[0-9.]+$ ]]; then san+="IP:$n,"; else san+="DNS:$n,"; fi
  done
  openssl req -x509 -newkey rsa:2048 -nodes -days 825 -subj "/CN=Pult" \
    -addext "subjectAltName=${san%,}" -addext "extendedKeyUsage=serverAuth" \
    -keyout certs/pult-key.pem -out certs/pult.pem
  echo "Self-signed certificate in certs/ (install mkcert for a smoother setup)."
fi
