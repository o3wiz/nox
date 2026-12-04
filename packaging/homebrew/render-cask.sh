#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF' >&2
Usage:
  render-cask.sh --version VERSION --checksums SHA256SUMS.txt [--output PATH]
  render-cask.sh --version VERSION --arm64-sha256 SHA --x86_64-sha256 SHA [--output PATH]
EOF
  exit 1
}

VERSION=""
CHECKSUMS_FILE=""
ARM64_SHA256=""
X86_64_SHA256=""
OUTPUT_PATH=""

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      [ $# -ge 2 ] || usage
      VERSION="${2#v}"
      shift 2
      ;;
    --checksums)
      [ $# -ge 2 ] || usage
      CHECKSUMS_FILE="$2"
      shift 2
      ;;
    --arm64-sha256)
      [ $# -ge 2 ] || usage
      ARM64_SHA256="$2"
      shift 2
      ;;
    --x86_64-sha256)
      [ $# -ge 2 ] || usage
      X86_64_SHA256="$2"
      shift 2
      ;;
    --output)
      [ $# -ge 2 ] || usage
      OUTPUT_PATH="$2"
      shift 2
      ;;
    -h|--help)
      usage
      ;;
    *)
      echo "Error: unknown argument: $1" >&2
      usage
      ;;
  esac
done

if [ -z "$VERSION" ]; then
  echo "Error: --version is required" >&2
  usage
fi

extract_sha256() {
  local file="$1"
  local artifact="$2"
  awk -v target="$artifact" '
    {
      name = $2
      sub(/^\*/, "", name)
      sub(/^.*\//, "", name)
      if (name == target) {
        print tolower($1)
        exit
      }
    }
  ' "$file"
}

if [ -n "$CHECKSUMS_FILE" ]; then
  if [ ! -f "$CHECKSUMS_FILE" ]; then
    echo "Error: checksums file not found: $CHECKSUMS_FILE" >&2
    exit 1
  fi
  ARM64_ARTIFACT="Nox-${VERSION}-arm64.dmg"
  X86_64_ARTIFACT="Nox-${VERSION}-x86_64.dmg"
  ARM64_SHA256="$(extract_sha256 "$CHECKSUMS_FILE" "$ARM64_ARTIFACT")"
  X86_64_SHA256="$(extract_sha256 "$CHECKSUMS_FILE" "$X86_64_ARTIFACT")"
  if [ -z "$ARM64_SHA256" ]; then
    echo "Error: missing checksum for ${ARM64_ARTIFACT} in ${CHECKSUMS_FILE}" >&2
    exit 1
  fi
  if [ -z "$X86_64_SHA256" ]; then
    echo "Error: missing checksum for ${X86_64_ARTIFACT} in ${CHECKSUMS_FILE}" >&2
    exit 1
  fi
fi

validate_sha256() {
  local label="$1"
  local value="$2"
  if [[ ! "$value" =~ ^[0-9a-f]{64}$ ]]; then
    echo "Error: invalid ${label} SHA-256 digest: '${value}'" >&2
    exit 1
  fi
}

ARM64_SHA256="$(printf '%s' "$ARM64_SHA256" | tr '[:upper:]' '[:lower:]')"
X86_64_SHA256="$(printf '%s' "$X86_64_SHA256" | tr '[:upper:]' '[:lower:]')"

validate_sha256 "arm64" "$ARM64_SHA256"
validate_sha256 "x86_64" "$X86_64_SHA256"

render() {
  cat <<EOF
cask "nox" do
  arch arm: "arm64", intel: "x86_64"

  version "${VERSION}"
  sha256 arm:   "${ARM64_SHA256}",
         intel: "${X86_64_SHA256}"

  url "https://github.com/o3wiz/nox/releases/download/v#{version}/Nox-#{version}-#{arch}.dmg"
  name "Nox"
  desc "Native GPU-accelerated log explorer"
  homepage "https://github.com/o3wiz/nox"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: :monterey

  app "Nox.app"
  binary "#{appdir}/Nox.app/Contents/MacOS/nox"

  zap trash: [
    "~/.config/nox",
    "~/Library/Application Support/nox",
  ]

  caveats <<~EOS
    Nox releases are ad-hoc signed (not notarized with an Apple Developer ID).
    If macOS Gatekeeper blocks the first launch, run:
      xattr -cr "#{appdir}/Nox.app"

    Note: The linked 'nox' CLI shares its name with Homebrew's Python 'nox' formula.
    If that formula is installed, Homebrew skips linking the CLI binary and still installs Nox.app.
  EOS
end
EOF
}

if [ -n "$OUTPUT_PATH" ]; then
  mkdir -p "$(dirname "$OUTPUT_PATH")"
  render > "$OUTPUT_PATH"
else
  render
fi
