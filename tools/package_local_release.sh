#!/bin/bash
# Build the release zip on your own Mac (when GitHub's Mac runners are not available) and check
# that no build path, user name or private word is left inside before you upload it.
#
#   cd ~/physical-timpani-public && tools/package_local_release.sh
#
# Result: dist/Physical Timpani.zip (VST3 with an ad-hoc signature + install.command).
# Upload it by hand: GitHub (public account) -> Releases -> the tag -> Edit / Create -> attach.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
PATTERNS=${TIMPANI_PRIVATE_PATTERNS:-$HOME/.timpani_private_patterns}
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

echo "== build (the first time takes a few minutes)"
# later --remap-path-prefix wins, so the repo folder becomes /src and the rest of $HOME /build
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$(pwd)=/src"
cargo xtask bundle phys_timpani --release

SRC="target/bundled/Physical Timpani.vst3"
BIN="$SRC/Contents/MacOS/Physical Timpani"
# debug symbols keep the home folder in their paths; cargo's own strip can fail with only a warning
strip -S "$BIN"
codesign --force --deep -s - "$SRC"

echo "== check for build paths and private words"
# whole file, byte by byte: strings on macOS skips parts of a Mach-O file
bad=$(LC_ALL=C grep -a -i -o -E ".{0,60}(/Users/|$(whoami)).{0,60}" "$BIN" || true)
if [ -s "$PATTERNS" ]; then
  bad+=$(LC_ALL=C grep -a -i -o -E -f "$PATTERNS" "$BIN" || true)
  bad+=$(grep -i -E -f "$PATTERNS" "$SRC/Contents/Info.plist" tools/install.command || true)
else
  echo "warning: $PATTERNS not found; checked only /Users/ and your user name"
fi
if [ -n "$bad" ]; then echo "STOP: found in the plug-in:"; echo "$bad" | sort -u | head -20; exit 1; fi
codesign -dvv "$SRC" 2>&1 | grep -E 'Signature|Authority|TeamIdentifier' || true

echo "== package"
PKG="dist/Physical Timpani"
rm -rf dist && mkdir -p "$PKG"
ditto --norsrc --noextattr "$SRC" "$PKG/Physical Timpani.vst3"
cp tools/install.command "$PKG/install.command"
chmod +x "$PKG/install.command"
(cd dist && ditto -c -k --norsrc --noextattr --keepParent "Physical Timpani" "Physical Timpani.zip")
if unzip -Z1 "dist/Physical Timpani.zip" | grep -q '__MACOSX'; then echo "STOP: zip has __MACOSX"; exit 1; fi

echo ""
echo "OK: $(pwd)/dist/Physical Timpani.zip"
open dist
