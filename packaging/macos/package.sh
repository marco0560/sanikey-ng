#!/usr/bin/env bash
set -euo pipefail

# Run from the repository root on macOS, after building both binaries.
version="${1:?Usage: packaging/macos/package.sh VERSION}"
base_version="${version%%[-+]*}"
if [[ ! "$base_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Invalid workspace version: $version" >&2
    exit 1
fi
stage="dist/macos-dmg"
app="$stage/SaniKey NG.app"
iconset="dist/sanikey.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"
cp target/release/sanikey-desktop "$app/Contents/MacOS/"
cp target/release/sanikey "$app/Contents/MacOS/"
cp packaging/macos/Info.plist "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $base_version" "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $base_version" "$app/Contents/Info.plist"
icon=crates/sanikey-desktop/assets/sanikey-icon.png
for size in 16 32 128 256; do
    sips -z "$size" "$size" "$icon" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$icon" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
# The source is 256px; the 512px variants are upscaled for the icon format.
sips -z 512 512 "$icon" --out "$iconset/icon_512x512.png" >/dev/null
sips -z 1024 1024 "$icon" --out "$iconset/icon_512x512@2x.png" >/dev/null
iconutil -c icns "$iconset" -o "$app/Contents/Resources/sanikey.icns"
ln -s /Applications "$stage/Applications"
plutil -lint "$app/Contents/Info.plist"
hdiutil create -volname "SaniKey NG" -srcfolder "$stage" -format UDZO "dist/sanikey-ng-v${version}-macos-aarch64.dmg"
