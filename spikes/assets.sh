#!/bin/sh
# pixelfx를 spikes/out/pixelfx에 내려받고 슬라임 시트를 spikes/out/assets/에 굽는다(질문 7).
# 여러 번 실행해도 된다: clone은 없을 때만 하고, 시트는 매번 다시 굽는다.
#
# 결과:
#   spikes/out/assets/<색>/critters/slime/slime.png, slime.json  (pixelfx가 그 팔레트로 직접 구운 시트)
#     green(기본 팔레트), blue(계획의 비교 대상), 그리고 비교용 purple, orange, pink, teal, yellow
#   spikes/out/assets/layers/slime-color.png, slime-light.png, slime.json  (초록을 color 층과 glow 층으로 나눔, layers.mjs)
#   spikes/out/assets/layers/slime-light-<색>.png  (glow 층만 그 팔레트로 따로 구움)
set -eu

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PFX="$REPO/spikes/out/pixelfx"
OUT="$REPO/spikes/out/assets"

if [ ! -d "$PFX" ]; then
  git clone --depth 1 https://github.com/patch-gg/pixelfx "$PFX"
fi
echo "pixelfx $(git -C "$PFX" rev-parse HEAD)"

# 에이전트 팔레트(7단계). 순서는 overlay의 펫 순서와 같다. 초록은 slime.js의 기본 팔레트(그래서 --opts 없이 굽는다),
# 파랑은 계획에 적힌 값.
# 나머지 5개는 이 실험에서 파랑과 같은 밝기 단계로 정한 시안이다(계획 3에서 확정).
GREEN='#061412,#0b2f2b,#12594a,#1f8f4f,#47c752,#a6f06a,#f0ffd2'
BLUE='#060a1a,#0b1a3f,#123a7a,#1f62b8,#4796e6,#a6d4ff,#f0f8ff'
PURPLE='#0f0618,#25103f,#45207a,#6b34b8,#9a5ce6,#cfa6ff,#f6f0ff'
ORANGE='#1a0b04,#3f1c08,#7a3a10,#b8621f,#e69447,#ffd0a6,#fff6f0'
PINK='#1a0610,#3f0b2a,#7a1255,#b81f7e,#e647a8,#ffa6d8,#fff0f8'
TEAL='#04141a,#08323f,#10627a,#1f98b8,#47c8e6,#a6eeff,#f0fcff'
YELLOW='#1a1604,#3f3608,#7a6810,#b89c1f,#e6cc47,#fff2a6,#fffcf0'

opts() { printf '{"palette":["%s"]}' "$(printf '%s' "$1" | sed 's/,/","/g')"; }

# render.mjs와 layers.mjs는 node 내장 모듈만 쓴다(npm install 필요 없음).
cd "$PFX"
node tools/render.mjs critters/slime --sheet --out "$OUT/green"
node tools/render.mjs critters/slime --sheet --opts "$(opts "$BLUE")" --out "$OUT/blue"
node tools/render.mjs critters/slime --sheet --opts "$(opts "$PURPLE")" --out "$OUT/purple"
node tools/render.mjs critters/slime --sheet --opts "$(opts "$ORANGE")" --out "$OUT/orange"
node tools/render.mjs critters/slime --sheet --opts "$(opts "$PINK")" --out "$OUT/pink"
node tools/render.mjs critters/slime --sheet --opts "$(opts "$TEAL")" --out "$OUT/teal"
node tools/render.mjs critters/slime --sheet --opts "$(opts "$YELLOW")" --out "$OUT/yellow"
node "$REPO/spikes/layers.mjs" "$PFX" "$OUT/layers" blue="$BLUE" purple="$PURPLE" orange="$ORANGE" pink="$PINK" teal="$TEAL" yellow="$YELLOW"
