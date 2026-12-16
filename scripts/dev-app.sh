#!/bin/sh
# 개발용 .app 번들을 만든다(계획 4 Task 10). 로그인 항목(SMAppService.mainApp)과 자동화 권한 창은
# 번들 ID가 있는 .app에서만 동작하므로 손으로 하는 확인(Task 10 Step 5, Task 12)은 이 번들로 한다.
#
#   sh scripts/dev-app.sh [--release]
#
# 결과: target/dev-app/busypets.app
#   Contents/MacOS/busypets, Contents/Info.plist, Contents/Resources/assets/,
#   Contents/Resources/ko.lproj/InfoPlist.strings (자동화 권한 문구의 한국어판)
# 마지막에 ad-hoc 서명(codesign --sign -)을 한다. dmg는 만들지 않는다(계획 5 build-app.sh가 넓힌다).
# /Applications로 복사하지 않는다. 옮길 때는 Finder로 끌어 옮긴다(스크립트로 복사하면 hook 경로 시험이 틀어진다).
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

PROFILE=debug
CARGO_FLAGS=""
case "${1:-}" in
    "") ;;
    --release)
        PROFILE=release
        CARGO_FLAGS="--release"
        ;;
    *)
        echo "usage: sh scripts/dev-app.sh [--release]" >&2
        exit 2
        ;;
esac

# 이름과 번들 ID는 brand.rs에만 있다(Global Constraints).
BRAND=crates/app/src/brand.rs
NAME=$(sed -n 's/^pub const APP_NAME: &str = "\(.*\)";$/\1/p' "$BRAND")
BUNDLE_ID=$(sed -n 's/^pub const BUNDLE_ID: &str = "\(.*\)";$/\1/p' "$BRAND")
if [ -z "$NAME" ] || [ -z "$BUNDLE_ID" ]; then
    echo "dev-app: APP_NAME or BUNDLE_ID not found in $BRAND" >&2
    exit 1
fi
# cargo pkgid: path+file:///…/crates/app#busypets@0.1.0
VERSION=$(cargo pkgid -p busypets | sed 's/.*[@#]//')

# shellcheck disable=SC2086 # CARGO_FLAGS는 비었거나 단어 하나다.
cargo build -p busypets $CARGO_FLAGS

OUT="$ROOT/target/dev-app"
APP="$OUT/$NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/ko.lproj"
cp "target/$PROFILE/busypets" "$APP/Contents/MacOS/$NAME"
# 앱은 실행 파일 기준 ../Resources/assets를 찾는다(Task 11 assets_dir).
ditto assets "$APP/Contents/Resources/assets"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>$BUNDLE_ID</string>
	<key>CFBundleName</key>
	<string>$NAME</string>
	<key>CFBundleExecutable</key>
	<string>$NAME</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleShortVersionString</key>
	<string>$VERSION</string>
	<key>CFBundleVersion</key>
	<string>$VERSION</string>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>LSUIElement</key>
	<true/>
	<key>NSAppleEventsUsageDescription</key>
	<string>When you click a pet, ${NAME} brings that agent's terminal or editor window to the front.</string>
</dict>
</plist>
EOF

# 자동화 권한 창 문구의 한국어판(Task 7a).
cat > "$APP/Contents/Resources/ko.lproj/InfoPlist.strings" <<EOF
"NSAppleEventsUsageDescription" = "펫을 누르면 ${NAME}가 그 에이전트의 터미널이나 편집기 창을 앞으로 가져옵니다.";
EOF

plutil -lint "$APP/Contents/Info.plist" "$APP/Contents/Resources/ko.lproj/InfoPlist.strings" >/dev/null
codesign --force --deep --sign - "$APP"

echo "app: $APP"
