#!/bin/zsh
# Builds Warlords on this Mac and puts it in your own Applications folder.
set -e
cd "${0:A:h}/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release

app="$PWD/target/Warlords.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/warlords "$app/Contents/MacOS/warlords"

set="$PWD/target/icon.iconset"
rm -rf "$set"
mkdir -p "$set"
for s in 16 32 128 256 512; do
  sips -z $s $s mac/icon.png --out "$set/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) mac/icon.png --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/icon.icns"

cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Warlords</string>
  <key>CFBundleDisplayName</key><string>Warlords</string>
  <key>CFBundleIdentifier</key><string>local.warlords</string>
  <key>CFBundleExecutable</key><string>warlords</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.4</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.strategy-games</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
codesign --force --sign - "$app"

mkdir -p "$HOME/Applications"
rm -rf "$HOME/Applications/Warlords.app"
cp -R "$app" "$HOME/Applications/"
echo "Warlords is in $HOME/Applications. Start it with: open ~/Applications/Warlords.app"
