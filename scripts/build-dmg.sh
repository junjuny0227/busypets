#!/bin/sh
# dist/busypets.app을 .dmg로 묶고 체크섬을 만든다(계획 5 Task 2). 먼저 scripts/build-app.sh를 돌린다.
#
#   sh scripts/build-dmg.sh <version>
#
# 결과: dist/busypets-<version>.dmg        볼륨 이름 busypets, 안에 busypets.app과 Applications -> /Applications
#                                          바로가기, UDZO 압축
#       dist/busypets-<version>.dmg.sha256 `shasum -a 256` 형식(dist 안에서 `shasum -a 256 -c`로 확인)
#
# 도구는 hdiutil이다. macOS 27.2의 `diskutil image create from --format UDZO`도 같은 모양(앱 + Applications
# 바로가기, UDZO)을 만들었지만 macOS 27에서 새로 생긴 명령이라 CI의 macos-latest에는 없을 수 있다. 로컬과
# CI가 같은 도구를 쓰도록 hdiutil을 쓰고 deprecated 경고는 무시한다(계획 5 "변경 기록").
# 스테이징 폴더로는 ditto로 옮긴다(빌드 산출물이라 격리 표시와 무관하다).
set -eu

if [ $# -ne 1 ]; then
    echo "usage: sh scripts/build-dmg.sh <version>" >&2
    exit 2
fi
VERSION=$1

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

NAME=$(sed -n 's/^pub const APP_NAME: &str = "\(.*\)";$/\1/p' crates/app/src/brand.rs)
APP="dist/$NAME.app"
if [ ! -d "$APP" ]; then
    echo "build-dmg: $APP not found; run sh scripts/build-app.sh $VERSION first" >&2
    exit 1
fi
APP_VERSION=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")
if [ "$APP_VERSION" != "$VERSION" ]; then
    echo "build-dmg: $APP is version $APP_VERSION, not $VERSION" >&2
    exit 1
fi
codesign --verify --deep --strict "$APP"

DMG_NAME="$NAME-$VERSION.dmg"
DMG="dist/$DMG_NAME"
STAGE=$(mktemp -d "${TMPDIR:-/tmp}/build-dmg.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT INT TERM

ditto "$APP" "$STAGE/$NAME.app"
ln -s /Applications "$STAGE/Applications"

rm -f "$DMG" "$DMG.sha256"
hdiutil create -quiet -volname "$NAME" -srcfolder "$STAGE" -format UDZO -ov "$DMG"

(cd dist && shasum -a 256 "$DMG_NAME" > "$DMG_NAME.sha256")

echo "dmg: $ROOT/$DMG"
echo "sha256: $(cat "$DMG.sha256")"
