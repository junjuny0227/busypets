#!/bin/sh
# 질문 8: probe_app을 ad-hoc 서명한 ProbeAgentPet.app으로 묶고 dmg를 만든다.
# 결과: spikes/out/ProbeAgentPet.app, spikes/out/ProbeAgentPet.dmg (dmg 안에는 앱과 /Applications 바로가기)
# 여러 번 실행해도 된다(매번 다시 만든다). 공증은 하지 않는다.
set -eu

REPO="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$REPO/spikes/out"
APP="$OUT/ProbeAgentPet.app"
DMG="$OUT/ProbeAgentPet.dmg"
STAGE="$OUT/dmg-root"

cargo build --release --manifest-path "$REPO/spikes/probe/Cargo.toml" --bin probe_app

rm -rf "$APP" "$DMG" "$STAGE"
mkdir -p "$APP/Contents/MacOS"
cp "$REPO/spikes/probe/target/release/probe_app" "$APP/Contents/MacOS/probe_app"
cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>io.github.junjuny0227.agentpet.probe</string>
	<key>CFBundleName</key>
	<string>ProbeAgentPet</string>
	<key>CFBundleExecutable</key>
	<string>probe_app</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleShortVersionString</key>
	<string>0.0.1</string>
	<key>CFBundleVersion</key>
	<string>1</string>
	<key>LSUIElement</key>
	<true/>
</dict>
</plist>
EOF

codesign --force --deep --sign - "$APP"

mkdir -p "$STAGE"
ditto "$APP" "$STAGE/ProbeAgentPet.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname ProbeAgentPet -srcfolder "$STAGE" -format UDZO "$DMG"
rm -rf "$STAGE"

echo "app: $APP"
echo "dmg: $DMG"
