#!/usr/bin/env bash
# The original, ZIP, and mounted DMG must all contain the same signed app.
set -euo pipefail
app='InkPage PDF.app'
dist="${INKPAGE_MAC_DIR:-release}"
source_app="$dist/mac-universal/$app"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
bundle="$dist/InkPage-PDF-$version-mac-universal"
scratch="$(mktemp -d)"
mount="$scratch/dmg"
cleanup() {
  if [[ -d "$mount/$app" ]]; then hdiutil detach "$mount" -quiet; fi
  if [[ ! -e "$mount/$app" ]]; then rm -rf "$scratch"; fi
}
trap cleanup EXIT
mkdir -p "$mount" "$scratch/zip" "$scratch/profile"
hdiutil verify -quiet "$bundle.dmg"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$bundle.dmg"
ditto -x -k "$bundle.zip" "$scratch/zip"
for path in "$source_app" "$mount/$app" "$scratch/zip/$app"; do
  codesign --verify --strict --deep "$path"
  info="$path/Contents/Info.plist"
  [[ "$(plutil -extract CFBundleShortVersionString raw "$info")" == "$version" ]]
  for binary in "MacOS/InkPage PDF" "Frameworks/libpdfium.dylib"; do
    archs="$(lipo -archs "$path/Contents/$binary")"
    [[ " $archs " == *" arm64 "* && " $archs " == *" x86_64 "* ]]
  done
  for resource in NotoSansSC-Regular.ttf icon.icns icon-small.png sample.pdf sample-preview.png Licenses/LICENSE; do
    test -s "$path/Contents/Resources/$resource"
  done
  [[ ! -e "$path/Contents/Resources/app.asar" ]]
  if LC_ALL=C grep -aFq INKPAGE_QA_DIR "$path/Contents/MacOS/InkPage PDF"; then
    echo 'Refusing to package a QA build.' >&2
    exit 1
  fi
  diff -qr "$source_app/Contents" "$path/Contents"
done
test "$(readlink "$mount/Applications")" = /Applications
echo "PASS  Universal app, DMG, ZIP, resource and signature checks"
xcrun clang -fobjc-arc tests/mac-launch.m -o "$scratch/launch" -framework Cocoa -framework CoreGraphics
"$scratch/launch" "$mount/$app/Contents/MacOS/InkPage PDF" "$scratch/profile" "$PWD/assets/sample.pdf"
echo "PASS  Mounted DMG opened a PDF and exited"
# Exercise Launch Services on the actual bundle when the fixture is available.
if [[ -d test-results/desktop ]]; then
  project="$(find test-results/desktop -name '报价修订.inkpage' -print -quit)"
  if [[ -n "$project" ]]; then
    mkdir "$scratch/open-profile"
    cp "$project" "$scratch/报价修订.inkpage"
    xcrun clang -fobjc-arc tests/mac-open.m -o "$scratch/open" -framework Cocoa
    "$scratch/open" "$(cd "$source_app" && pwd -P)" "$scratch/open-profile" \
        "$PWD/assets/sample.pdf" "$scratch/报价修订.inkpage"
    echo "PASS  Cold and warm Launch Services file opens"
  fi
fi
