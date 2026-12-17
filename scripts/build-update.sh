#!/bin/sh
# 앱 안 자동 업데이트 파일을 만든다(계획 5 Task 4a). release.yml이 build-app.sh 다음에 부른다.
#
#   sh scripts/build-update.sh <version>
#
# 결과(dist/):
#   busypets-<version>-macos-universal.app.tar.gz      dist/busypets.app 하나를 담은 tar.gz
#   busypets-<version>-macos-universal.app.tar.gz.sig  minisign 서명(trusted comment "busypets <version>")
#   latest.json                                        버전, 플랫폼(darwin-aarch64, darwin-x86_64)별 URL과 서명
#
# 비밀 키는 환경 변수로만 받는다: BUSYPETS_UPDATE_KEY(키 파일 내용, GitHub Actions secret) 또는
# BUSYPETS_UPDATE_KEY_FILE(로컬 키 파일 경로). 없으면 실패한다. 서명 없는 업데이트는 만들지 않는다.
# 서명한 뒤 packaging/update-public.key(앱에 들어가는 공개 키)로 다시 검증하므로 짝이 아닌 키는 여기서 멈춘다.
set -eu

if [ $# -ne 1 ]; then
    echo "usage: sh scripts/build-update.sh <version>" >&2
    exit 2
fi
VERSION=$1

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

BRAND=crates/app/src/brand.rs
NAME=$(sed -n 's/^pub const APP_NAME: &str = "\(.*\)";$/\1/p' "$BRAND")
REPO=$(sed -n 's/^pub const REPO: &str = "\(.*\)";$/\1/p' "$BRAND")
if [ -z "$NAME" ] || [ -z "$REPO" ]; then
    echo "build-update: APP_NAME or REPO not found in $BRAND" >&2
    exit 1
fi

if [ -z "${BUSYPETS_UPDATE_KEY:-}" ] && [ -z "${BUSYPETS_UPDATE_KEY_FILE:-}" ]; then
    echo "build-update: no signing key (BUSYPETS_UPDATE_KEY or BUSYPETS_UPDATE_KEY_FILE); refusing to build an unsigned update" >&2
    exit 1
fi

APP="dist/$NAME.app"
PLIST_VERSION=$(/usr/bin/plutil -extract CFBundleShortVersionString raw -o - "$APP/Contents/Info.plist")
if [ "$PLIST_VERSION" != "$VERSION" ]; then
    echo "build-update: $APP is $PLIST_VERSION, not $VERSION" >&2
    exit 1
fi
codesign --verify --deep --strict "$APP"

ARCHIVE="dist/$NAME-$VERSION-macos-universal.app.tar.gz"
rm -f "$ARCHIVE" "$ARCHIVE.sig" dist/latest.json
# COPYFILE_DISABLE: macOS tar가 확장 속성을 ._ 파일로 넣지 않게 한다.
COPYFILE_DISABLE=1 tar -czf "$ARCHIVE" -C dist "$NAME.app"

# 푼 번들의 서명이 그대로인지 본다(앱이 받은 뒤 하는 검사와 같다).
CHECK=$(mktemp -d)
trap 'rm -rf "$CHECK"' EXIT
tar -xzf "$ARCHIVE" -C "$CHECK"
if [ "$(ls "$CHECK")" != "$NAME.app" ]; then
    echo "build-update: archive must hold only $NAME.app" >&2
    exit 1
fi
codesign --verify --deep --strict "$CHECK/$NAME.app"

SIGN="cargo run --release --locked -q -p busypets-update-sign --"
$SIGN sign "$ARCHIVE" "$VERSION" packaging/update-public.key
$SIGN manifest "$ARCHIVE" "$VERSION" "$REPO" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" dist/latest.json

echo "update: $ARCHIVE ($(du -h "$ARCHIVE" | cut -f 1)), $ARCHIVE.sig, dist/latest.json"
