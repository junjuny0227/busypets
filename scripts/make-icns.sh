#!/bin/sh
# 1024×1024 앱 아이콘 PNG로 .icns를 만든다(계획 5 Task 1).
#
#   sh scripts/make-icns.sh <1024 png> <out.icns>
#
# 아이콘은 64×64 픽셀 격자를 16배로 키운 픽셀아트다(art/icons.mjs). 줄일 때도 보간 없이(nearest) 줄여야
# 칸 경계가 흐려지지 않는다. sips에는 nearest 옵션이 없어 크기 조절은 CoreGraphics(interpolationQuality
# none)로 하는 작은 Swift 스크립트가 하고, sips는 입력 크기 확인에만 쓴다. 계획 3에는 작은 크기 아이콘이
# 따로 없어 모든 크기를 1024에서 만든다(16·32는 64 격자보다 작아 칸 일부가 빠진다).
# 묶기는 iconutil -c icns. Xcode 명령행 도구만 있으면 된다.
set -eu

if [ $# -ne 2 ]; then
    echo "usage: sh scripts/make-icns.sh <1024 png> <out.icns>" >&2
    exit 2
fi
SRC=$1
OUT=$2

W=$(sips -g pixelWidth "$SRC" | awk '/pixelWidth/ {print $2}')
H=$(sips -g pixelHeight "$SRC" | awk '/pixelHeight/ {print $2}')
if [ "$W" != 1024 ] || [ "$H" != 1024 ]; then
    echo "make-icns: $SRC is ${W}x${H}, expected 1024x1024" >&2
    exit 1
fi

WORK=$(mktemp -d "${TMPDIR:-/tmp}/make-icns.XXXXXX")
trap 'rm -rf "$WORK"' EXIT INT TERM
SET="$WORK/AppIcon.iconset"
mkdir -p "$SET"

cat > "$WORK/resize.swift" <<'EOF'
// 사용법: resize <src png> <out dir> <이름:크기>...  — nearest로 줄여 PNG로 쓴다.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let args = CommandLine.arguments
guard args.count >= 4,
      let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: args[1]) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
    FileHandle.standardError.write("resize: cannot read \(args.count > 1 ? args[1] : "")\n".data(using: .utf8)!)
    exit(1)
}
let space = CGColorSpace(name: CGColorSpace.sRGB)!
for spec in args[3...] {
    let parts = spec.split(separator: ":")
    guard parts.count == 2, let size = Int(parts[1]) else { exit(2) }
    guard let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                              space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { exit(1) }
    ctx.interpolationQuality = .none
    ctx.draw(image, in: CGRect(x: 0, y: 0, width: size, height: size))
    let url = URL(fileURLWithPath: args[2]).appendingPathComponent(String(parts[0]))
    guard let out = ctx.makeImage(),
          let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { exit(1) }
    CGImageDestinationAddImage(dest, out, nil)
    if !CGImageDestinationFinalize(dest) { exit(1) }
}
EOF

swiftc -O -o "$WORK/resize" "$WORK/resize.swift"
"$WORK/resize" "$SRC" "$SET" \
    icon_16x16.png:16 icon_16x16@2x.png:32 \
    icon_32x32.png:32 icon_32x32@2x.png:64 \
    icon_128x128.png:128 icon_128x128@2x.png:256 \
    icon_256x256.png:256 icon_256x256@2x.png:512 \
    icon_512x512.png:512
# 1024는 원본 그대로 쓴다.
cp "$SRC" "$SET/icon_512x512@2x.png"

mkdir -p "$(dirname "$OUT")"
iconutil -c icns -o "$OUT" "$SET"
echo "icns: $OUT"
