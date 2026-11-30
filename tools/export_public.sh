#!/bin/bash
# Export a clean, single-commit copy of this repository for public release.
#
#   tools/export_public.sh <output-dir> "<public name>" "<public email>" [git-ref]
#
# - Takes only files tracked by git at <git-ref> (default HEAD); nothing untracked, no history.
# - Drops the paths listed in tools/public_exclude.txt and puts release/README.md and
#   release/INSTALL.md at the top level.
# - Refuses to finish if it finds audio files, or any line of the private pattern file
#   (default ~/.timpani_private_patterns, outside the repo, one case-insensitive
#   extended regex per line: your real name, university, e-mail, user name, ...).
# - Makes ONE commit with the given public identity and a UTC timestamp, with Claude as co-author.
# - Adds NO remote and pushes nothing. Pushing to the new account is up to you.
set -euo pipefail

OUT=${1:?usage: $0 <output-dir> "<public name>" "<public email>" [git-ref]}
PUB_NAME=${2:?public name missing}
PUB_EMAIL=${3:?public email missing}
REF=${4:-HEAD}
PATTERNS=${TIMPANI_PRIVATE_PATTERNS:-$HOME/.timpani_private_patterns}

ROOT=$(git rev-parse --show-toplevel)
cd "$ROOT"
[ -e "$OUT" ] && { echo "error: $OUT already exists; give a new directory"; exit 1; }
[ -s "$PATTERNS" ] || { echo "error: private pattern file $PATTERNS is missing or empty"; exit 1; }

mkdir -p "$OUT"
git archive --format=tar "$REF" | tar -x -C "$OUT"

# 1. excluded paths
while IFS= read -r p; do
  case "$p" in ''|\#*) continue;; esac
  rm -rf "${OUT:?}/$p"
done < tools/public_exclude.txt

# 2. public README / INSTALL
if [ -f "$OUT/release/README.md" ]; then
  mv "$OUT/release/README.md" "$OUT/README.md"
  [ -f "$OUT/release/INSTALL.md" ] && mv "$OUT/release/INSTALL.md" "$OUT/INSTALL.md"
  rmdir "$OUT/release" 2>/dev/null || true
fi

# 3. checks
fail=0
audio=$(cd "$OUT" && find . -type f \( -iname '*.wav' -o -iname '*.aif' -o -iname '*.aiff' -o -iname '*.flac' \
        -o -iname '*.mp3' -o -iname '*.ogg' -o -iname '*.m4a' -o -iname '*.caf' -o -iname '*.exs' -o -iname '*.nki' \))
riff=$(cd "$OUT" && find . -type f -size +1k -exec sh -c 'head -c 12 "$1" | grep -aq "WAVE\|FORM" && echo "$1"' _ {} \;)
if [ -n "$audio$riff" ]; then echo "FAIL: audio-like files:"; echo "$audio$riff"; fail=1; fi
[ -e "$OUT/.ref_dir" ] && { echo "FAIL: .ref_dir present"; fail=1; }

hits=$(grep -r -I -i -n -E -f "$PATTERNS" "$OUT" || true)
# binary files (PDF, PNG, .npy): search their text too
while IFS= read -r f; do
  if [[ "$f" == *.pdf ]] && command -v pdftotext >/dev/null; then
    t=$( (pdftotext -q "$f" - ; pdfinfo "$f" 2>/dev/null) | grep -i -E -f "$PATTERNS" || true)
  else
    t=$(strings "$f" | grep -i -E -f "$PATTERNS" || true)
  fi
  [ -n "$t" ] && hits+=$'\n'"$f: $t"
done < <(find "$OUT" -type f \( -name '*.pdf' -o -name '*.png' -o -name '*.npy' \))
hits=$(printf '%s' "$hits" | sed '/^$/d')
if [ -n "$hits" ]; then echo "FAIL: private patterns found:"; echo "$hits" | cut -c1-200; fail=1; fi

if [ $fail -ne 0 ]; then echo "Export stopped. Nothing was committed. Fix the source repo and run again."; exit 1; fi

# 4. one commit, public identity, UTC
cd "$OUT"
git init -q -b main
git config user.name "$PUB_NAME"
git config user.email "$PUB_EMAIL"
git add -A
NOW=$(date -u +%Y-%m-%dT%H:%M:%S+0000)
GIT_AUTHOR_DATE=$NOW GIT_COMMITTER_DATE=$NOW TZ=UTC git commit -q -m "Initial public release" -m "Co-Authored-By: Claude <noreply@anthropic.com>"
echo "OK: $OUT (1 commit, $(git ls-files | wc -l | tr -d ' ') files, no remote)"
git log --format='  author: %an <%ae>  %ad' --date=iso
