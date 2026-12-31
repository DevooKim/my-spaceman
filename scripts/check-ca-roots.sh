#!/bin/sh
# Fails if this build could still trust the eMudhra intermediates whose private keys were
# disclosed in October 2026 (https://emudhra.we-have-a-problem.com).
#
# Spaceman's updater asks the system's `curl` on Security.framework
# (`src/updater/transport.blood`), so macOS validates the chain and no roots are bundled. curl's
# default backend trusts /etc/ssl/cert.pem instead, which still holds one of those roots:
#   - The updater must ask for Security.framework and refuse a curl without it.
#   - No tracked file may carry the affected roots as PEM (e.g. a vendored cacert.pem).
#   - Binaries passed as arguments must not embed the affected roots.
#
#   scripts/check-ca-roots.sh [binary...]
set -eu

repo="$(cd "$(dirname "$0")/.." && pwd)"
status=0

transport="$repo/src/updater/transport.blood"
if ! grep -qF '"CURL_SSL_BACKEND=secure-transport"' "$transport" ||
  ! grep -qF 'require_macos_trust()?' "$transport"; then
  echo "$transport no longer makes curl check certificates with Security.framework"
  status=1
fi

# First base64 line of "emSign ECC Root CA - G3" and "AAA Certificate Services".
if git -C "$repo" rev-parse --git-dir >/dev/null 2>&1; then
  pem=$(git -C "$repo" grep -l -F \
    -e MIICTjCCAdOgAwIBAgIKPPYHqWhwDtqLhDAKBggqhkjOPQQDAzBrMQswCQYDVQQG \
    -e MIIEMjCCAxqgAwIBAgIBATANBgkqhkiG9w0BAQUFADB7MQswCQYDVQQGEwJHQjEb \
    -- . ':!scripts/check-ca-roots.sh' || true)
  if [ -n "$pem" ]; then
    echo "Tracked files bundle a compromised root:"
    echo "$pem" | sed 's/^/  /'
    status=1
  fi
else
  echo "skipped PEM scan: $repo is not a git checkout"
fi

for bin in "$@"; do
  if [ ! -f "$bin" ]; then
    echo "$bin: no such file"
    status=1
    continue
  fi
  for cn in "emSign ECC Root CA - G3" "AAA Certificate Services"; do
    if LC_ALL=C grep -q -a -F "$cn" "$bin"; then
      echo "$bin embeds \"$cn\""
      status=1
    fi
  done
done

[ "$status" -eq 0 ] && echo "ok: no compromised eMudhra roots${1:+ in $*}"
exit "$status"
