#!/bin/sh
# pixelfx(https://github.com/patch-gg/pixelfx, MIT)를 고정한 커밋으로 art/.pixelfx/에 받는다.
# 여러 번 실행해도 된다: 없을 때만 clone하고, 있으면 고정한 커밋으로 맞춘다.
# 계획 1(eff3f4f:spikes/assets.sh)이 층 굽기를 확인한 커밋이다. 바꾸면 art/README.md를 함께 고친다.
set -eu

PIXELFX_COMMIT=5294518
REPO="$(cd "$(dirname "$0")/.." && pwd)"
PFX="$REPO/art/.pixelfx"

if [ ! -d "$PFX/.git" ]; then
  git clone --quiet https://github.com/patch-gg/pixelfx "$PFX"
fi
if ! git -C "$PFX" cat-file -e "$PIXELFX_COMMIT^{commit}" 2>/dev/null; then
  git -C "$PFX" fetch --quiet origin
fi
git -C "$PFX" checkout --quiet --detach "$PIXELFX_COMMIT"
echo "pixelfx $(git -C "$PFX" rev-parse HEAD)"
