#!/usr/bin/env bash
# Install InTouch v0.01 from GitHub Releases.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/SirCollins-Agency/InTouch/main/install.sh | bash
#
# Private repository? Set GITHUB_TOKEN to a token with Contents: Read.
# Override the install directory with INTOUCH_INSTALL_DIR.
set -euo pipefail

REPO="${INTOUCH_REPO:-SirCollins-Agency/InTouch}"
VERSION="${INTOUCH_VERSION:-latest}"
INSTALL_DIR="${INTOUCH_INSTALL_DIR:-$HOME/.local/bin}"
TOKEN="${GITHUB_TOKEN:-}"

say() { printf '%s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

command -v curl >/dev/null 2>&1 || fail "curl is required"
command -v tar >/dev/null 2>&1 || fail "tar is required"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) TARGET="x86_64-unknown-linux-gnu" ;;
  Linux-aarch64|Linux-arm64) TARGET="aarch64-unknown-linux-gnu" ;;
  Darwin-x86_64) TARGET="x86_64-apple-darwin" ;;
  Darwin-arm64) TARGET="aarch64-apple-darwin" ;;
  *) fail "unsupported platform: $(uname -s) $(uname -m)" ;;
esac

API="https://api.github.com/repos/${REPO}/releases"
if [ "$VERSION" = "latest" ]; then
  RELEASE_URL="${API}/latest"
else
  RELEASE_URL="${API}/tags/${VERSION}"
fi

auth_args=()
if [ -n "$TOKEN" ]; then
  auth_args=(-H "Authorization: Bearer ${TOKEN}")
fi

say "Resolving InTouch ${VERSION} for ${TARGET}…"
RELEASE_JSON="$(curl -fsSL "${auth_args[@]}" -H 'Accept: application/vnd.github+json' "$RELEASE_URL")" \
  || fail "could not read the release. For a private repository, set GITHUB_TOKEN."

ASSET="intouch-${TARGET}.tar.gz"
DOWNLOAD_URL="$(printf '%s' "$RELEASE_JSON" | grep -o "https://[^\"]*${ASSET}" | head -n 1 || true)"
CHECKSUM_URL="$(printf '%s' "$RELEASE_JSON" | grep -o "https://[^\"]*${ASSET}\.sha256" | head -n 1 || true)"

[ -n "$DOWNLOAD_URL" ] || fail "release asset ${ASSET} was not found"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

say "Downloading ${ASSET}…"
curl -fsSL "${auth_args[@]}" -o "${TMP_DIR}/${ASSET}" "$DOWNLOAD_URL"

if [ -n "$CHECKSUM_URL" ]; then
  curl -fsSL "${auth_args[@]}" -o "${TMP_DIR}/${ASSET}.sha256" "$CHECKSUM_URL"
  EXPECTED="$(awk '{print $1}' "${TMP_DIR}/${ASSET}.sha256" | head -n 1)"
  ACTUAL="$(sha256sum "${TMP_DIR}/${ASSET}" | awk '{print $1}')"
  [ "$EXPECTED" = "$ACTUAL" ] || fail "checksum verification failed"
  say "Checksum verified."
else
  say "warning: release checksum not found; continuing without verification" >&2
fi

mkdir -p "${TMP_DIR}/extract"
tar -xzf "${TMP_DIR}/${ASSET}" -C "${TMP_DIR}/extract"
[ -f "${TMP_DIR}/extract/intouch" ] || fail "intouch binary missing from archive"
[ -f "${TMP_DIR}/extract/intouch-relay" ] || fail "intouch-relay binary missing from archive"

mkdir -p "$INSTALL_DIR"
install -m 0755 "${TMP_DIR}/extract/intouch" "${INSTALL_DIR}/intouch"
install -m 0755 "${TMP_DIR}/extract/intouch-relay" "${INSTALL_DIR}/intouch-relay"

say ""
say "Installed:"
say "  ${INSTALL_DIR}/intouch"
say "  ${INSTALL_DIR}/intouch-relay"
say ""
say "Next:"
say "  ${INSTALL_DIR}/intouch init @yourhandle --name \"Your Name\""
say "  ${INSTALL_DIR}/intouch-relay"
say "  ${INSTALL_DIR}/intouch --help"
say ""
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) say "Add ${INSTALL_DIR} to PATH to run the commands by name." ;;
esac
