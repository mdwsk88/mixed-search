#!/bin/sh
# Builds dist/混合搜索.app: the window, and beside it the search program that clients get a copy of.
# Then puts it into the .dmg that people download.
# MIXED_SEARCH_SIGN names a certificate to sign with. That is for one's own computer and makes no .dmg:
# a certificate holds its owner's name.
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
# or the programs would hold the paths of the computer they were built on
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
cargo build --release -p mixed-search-app -p mixed-search-mcp
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="dist/new/混合搜索.app" # put together aside and then swapped in: the old one may be open
rm -rf dist/new dist/old
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/mixed-search-app target/release/mixed-search-mcp "$app/Contents/MacOS/"
cp app/icons/icon.icns "$app/Contents/Resources/"
/usr/bin/python3 -I scripts/licenses.py > "$app/Contents/Resources/LICENSES.txt"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>混合搜索</string>
<key>CFBundleDisplayName</key><string>混合搜索</string>
<key>CFBundleExecutable</key><string>mixed-search-app</string>
<key>CFBundleIdentifier</key><string>dev.mixedsearch.app</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
<key>CFBundleLocalizations</key><array><string>zh_CN</string><string>en</string></array>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
sign="${MIXED_SEARCH_SIGN:--}"
codesign --force --sign "$sign" "$app/Contents/MacOS/mixed-search-mcp"
codesign --force --sign "$sign" "$app"
codesign --verify --strict "$app"
if grep -rqa "$HOME/" "$app"; then echo "a path of this computer is left in the app" >&2; exit 1; fi
mkdir -p dist/old
[ ! -e "dist/混合搜索.app" ] || mv "dist/混合搜索.app" dist/old/
mv "$app" dist/
rm -rf dist/new dist/old
echo "dist/混合搜索.app $version"
[ "$sign" = - ] || exit 0
image="MixedSearch-$version-macos-$(uname -m).dmg"
/usr/bin/python3 -I scripts/dmg.py "dist/混合搜索.app" "dist/$image"
cd dist && shasum -a 256 "$image" > "$image.sha256"
echo "dist/$image"
