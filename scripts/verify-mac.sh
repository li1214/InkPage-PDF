#!/usr/bin/env bash
# Compare both redistributables to the tested .app, including the embedded code signature.
set -euo pipefail
app='InkPage PDF.app'
dist="${INKPAGE_MAC_DIR:-release}"
source_app="$dist/mac-universal/$app"
version="$(node -p 'require("./package.json").version')"
bundle="$dist/InkPage-PDF-$version-mac-universal"
scratch="$(mktemp -d)"
mount="$scratch/dmg"
cleanup() {
  if [[ -d "$mount/$app" ]]; then hdiutil detach "$mount" -quiet; fi
  if [[ ! -e "$mount/$app" ]]; then rm -rf "$scratch"; fi
}
trap cleanup EXIT
mkdir -p "$mount" "$scratch/zip"
hdiutil verify "$bundle.dmg"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$bundle.dmg"
ditto -x -k "$bundle.zip" "$scratch/zip"
for path in "$source_app" "$mount/$app" "$scratch/zip/$app"; do
  codesign --verify --strict --deep "$path"
  archs="$(lipo -archs "$path/Contents/MacOS/InkPage PDF")"
  [[ " $archs " == *" arm64 "* && " $archs " == *" x86_64 "* ]]
  cmp "$source_app/Contents/MacOS/InkPage PDF" "$path/Contents/MacOS/InkPage PDF"
  cmp "$source_app/Contents/Resources/app.asar" "$path/Contents/Resources/app.asar"
done
echo "PASS  Universal app, DMG, ZIP and embedded signatures"
export INKPAGE_EXECUTABLE="$mount/$app/Contents/MacOS/InkPage PDF"
INKPAGE_RESULTS=test-results/dmg node tests/desktop.mjs

# A system-generated document exercises font fallback and split text runs that
# our other typesetters do not reproduce. Read the result with Apple's PDFKit.
export INKPAGE_RESULTS=test-results/apple
mkdir -p "$INKPAGE_RESULTS"
xcrun clang -fobjc-arc tests/mac-text.m -o "$scratch/check" -framework Cocoa -framework PDFKit -framework CoreText -framework CoreGraphics
"$scratch/check" "$INKPAGE_RESULTS/系统排版.pdf"
node tests/mac-text.mjs
"$scratch/check" "$INKPAGE_RESULTS/改字核验.pdf" verify
echo 'PASS  CoreText to packaged app to PDFKit'
