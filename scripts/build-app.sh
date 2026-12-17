#!/bin/sh
# 배포용 .app 번들을 만든다(계획 5 Task 1). 로컬과 CI(ci.yml, release.yml)가 같은 스크립트를 쓴다.
#
#   sh scripts/build-app.sh <version>
#
# 결과: dist/busypets.app
#   Contents/MacOS/busypets           aarch64·x86_64 유니버설(lipo)
#   Contents/Info.plist               packaging/macos/Info.plist.template에서 만든다
#   Contents/Resources/AppIcon.icns   assets/icons/app-icon-1024.png에서(scripts/make-icns.sh)
#   Contents/Resources/assets/        앱이 실행 파일 기준 ../Resources/assets에서 찾는다(계획 4 Task 11 assets_dir)
#   Contents/Resources/LICENSE, NOTICE, THIRD-PARTY-LICENSES.txt (scripts/third-party-licenses.mjs, Node 필요)
#   Contents/Resources/ko.lproj/InfoPlist.strings  자동화 권한 문구의 한국어판
#
# <version>은 workspace Cargo.toml의 버전이어야 한다. Info.plist의 버전은 언제나 Cargo.toml에서 읽는다.
# 다르면(CI의 0.0.0-ci 같은 이름표) 경고만 하고 계속한다. 태그와 버전이 같은지는 release.yml의
# scripts/check-version.mjs가 막는다.
#
# 서명은 ad-hoc(codesign --sign -)만 한다. 공증하지 않는다. /Applications로 복사하지 않는다.
set -eu

if [ $# -ne 1 ]; then
    echo "usage: sh scripts/build-app.sh <version>" >&2
    exit 2
fi
LABEL=$1

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# 이름과 번들 ID는 brand.rs에만 있다.
BRAND=crates/app/src/brand.rs
NAME=$(sed -n 's/^pub const APP_NAME: &str = "\(.*\)";$/\1/p' "$BRAND")
BUNDLE_ID=$(sed -n 's/^pub const BUNDLE_ID: &str = "\(.*\)";$/\1/p' "$BRAND")
if [ -z "$NAME" ] || [ -z "$BUNDLE_ID" ]; then
    echo "build-app: APP_NAME or BUNDLE_ID not found in $BRAND" >&2
    exit 1
fi
# cargo pkgid: path+file:///…/crates/app#busypets@0.1.0
VERSION=$(cargo pkgid -p busypets | sed 's/.*[@#]//')
if [ "$LABEL" != "$VERSION" ]; then
    echo "build-app: warning: label $LABEL differs from Cargo version $VERSION; Info.plist uses $VERSION" >&2
fi

# 계획 1·4는 macOS 27.2에서만 확인했다. 그보다 낮은 버전은 확인하지 않아 계획 5 Global Constraints의
# 기본값 14.0을 쓴다. 실행 파일의 최소 버전(LC_BUILD_VERSION)도 같게 맞춘다.
MIN_MACOS=14.0
export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"

TARGETS="aarch64-apple-darwin x86_64-apple-darwin"
for t in $TARGETS; do
    cargo build --release --locked -p busypets --target "$t"
done

DIST="$ROOT/dist"
APP="$DIST/$NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/ko.lproj"

lipo -create -output "$APP/Contents/MacOS/$NAME" \
    "target/aarch64-apple-darwin/release/busypets" \
    "target/x86_64-apple-darwin/release/busypets"
ARCHS=$(lipo -archs "$APP/Contents/MacOS/$NAME")
for a in x86_64 arm64; do
    case " $ARCHS " in
        *" $a "*) ;;
        *)
            echo "build-app: executable is not universal (archs: $ARCHS)" >&2
            exit 1
            ;;
    esac
done

ditto assets "$APP/Contents/Resources/assets"
cp LICENSE NOTICE "$APP/Contents/Resources/"
node scripts/third-party-licenses.mjs "$APP/Contents/Resources/THIRD-PARTY-LICENSES.txt"
sh scripts/make-icns.sh assets/icons/app-icon-1024.png "$APP/Contents/Resources/AppIcon.icns"

sed -e "s|@NAME@|$NAME|g" \
    -e "s|@BUNDLE_ID@|$BUNDLE_ID|g" \
    -e "s|@VERSION@|$VERSION|g" \
    -e "s|@MIN_MACOS@|$MIN_MACOS|g" \
    packaging/macos/Info.plist.template > "$APP/Contents/Info.plist"
if grep -q '@[A-Z_]*@' "$APP/Contents/Info.plist"; then
    echo "build-app: unfilled placeholder in Info.plist" >&2
    exit 1
fi

cat > "$APP/Contents/Resources/ko.lproj/InfoPlist.strings" <<EOF
"NSAppleEventsUsageDescription" = "펫을 누르면 ${NAME}가 그 에이전트의 터미널이나 편집기 창을 앞으로 가져옵니다.";
EOF

plutil -lint "$APP/Contents/Info.plist" "$APP/Contents/Resources/ko.lproj/InfoPlist.strings" >/dev/null
codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

echo "app: $APP ($VERSION, $ARCHS)"
