#!/bin/sh
set -eu

REPO="fahadshahbaz/pace"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/1024x1024/apps"

need_cmd() {
    command -v "$1" >/dev/null 2>&1 || {
        echo "error: required command '$1' not found" >&2
        exit 1
    }
}

need_cmd curl
need_cmd tar

OS="$(uname -s)"
if [ "$OS" != "Linux" ]; then
    echo "error: this installer currently supports Linux only (detected: $OS)" >&2
    exit 1
fi

ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64) ARCH="x86_64" ;;
    *)
        echo "error: unsupported architecture '$ARCH'" >&2
        exit 1
        ;;
esac

if [ -n "${PACE_VERSION:-}" ]; then
    VERSION="$PACE_VERSION"
    case "$VERSION" in
        v*) ;;
        *) VERSION="v$VERSION" ;;
    esac
else
    VERSION="$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --connect-timeout 5 --max-time 15 -H "Accept: application/vnd.github+json" \
        -- "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
        | head -n 1)"
    if [ -z "$VERSION" ]; then
        echo "error: could not determine latest release for $REPO" >&2
        exit 1
    fi
fi

if ! printf '%s\n' "$VERSION" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?(\+[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'; then
    echo "error: invalid version tag '$VERSION'" >&2
    exit 1
fi

ASSET="pace-linux-${ARCH}.tar.gz"
BASE_URL="https://github.com/$REPO/releases/download/$VERSION"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading Pace $VERSION ($ASSET)..."
curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --connect-timeout 10 --max-time 120 -o "$TMP_DIR/$ASSET" -- "$BASE_URL/$ASSET"
curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --connect-timeout 10 --max-time 30 -o "$TMP_DIR/SHA256SUMS" -- "$BASE_URL/SHA256SUMS"

EXPECTED="$(awk -v asset="$ASSET" '
    /^[[:space:]]*(#|$)/ { next }
    {
        name = $2
        sub(/^\*/, "", name)
        if (name == asset && length($1) == 64 && $1 ~ /^[0-9a-fA-F]+$/) {
            print tolower($1)
            exit
        }
    }
' "$TMP_DIR/SHA256SUMS")"
if [ -z "$EXPECTED" ]; then
    echo "error: checksum entry for $ASSET not found in SHA256SUMS" >&2
    exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "$TMP_DIR/$ASSET" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "$TMP_DIR/$ASSET" | awk '{print $1}')"
else
    echo "error: sha256sum or shasum is required to verify the download" >&2
    exit 1
fi

if [ "$EXPECTED" != "$ACTUAL" ]; then
    echo "error: checksum mismatch for $ASSET" >&2
    exit 1
fi

tar -xzf "$TMP_DIR/$ASSET" --no-same-owner --no-same-permissions -C "$TMP_DIR"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$TMP_DIR/pace" "$BIN_DIR/.pace.tmp.$$"
mv -f "$BIN_DIR/.pace.tmp.$$" "$BIN_DIR/pace"
if [ -f "$TMP_DIR/pace.desktop" ]; then
    awk -v exe="$BIN_DIR/pace" '
        function format_exec(p,    out, i, c) {
            if (p ~ /[ \t"'\''\\><~|&;$*?#()`]/) {
                out = ""
                for (i = 1; i <= length(p); i++) {
                    c = substr(p, i, 1)
                    if (c == "\\" || c == "\"" || c == "$" || c == "`") out = out "\\" c
                    else if (c == "%") out = out "%%"
                    else out = out c
                }
                return "Exec=\"" out "\""
            }
            return "Exec=" p
        }
        BEGIN { exec_line = format_exec(exe) }
        !done && /^Exec=/ { print exec_line; done = 1; next }
        { print }
        END { if (!done) print exec_line }
    ' "$TMP_DIR/pace.desktop" > "$TMP_DIR/pace.desktop.resolved"
    install -m 644 "$TMP_DIR/pace.desktop.resolved" "$APP_DIR/pace.desktop"
fi
if [ -f "$TMP_DIR/pace.png" ]; then
    install -m 644 "$TMP_DIR/pace.png" "$ICON_DIR/pace.png"
fi

echo "Installed Pace $VERSION to $BIN_DIR/pace"
case ":${PATH}:" in
    *":$BIN_DIR:"*) ;;
    *)
        echo "Note: add $BIN_DIR to your PATH to launch 'pace' from any shell."
        ;;
esac
