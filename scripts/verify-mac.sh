#!/usr/bin/env bash
# Compare both redistributables to the tested .app, including the embedded code signature.
set -euo pipefail
app='InkPage PDF.app'
source_app="release/mac-universal/$app"
scratch="$(mktemp -d)"
mount="$scratch/dmg"
cleanup() {
  if [[ -d "$mount/$app" ]]; then hdiutil detach "$mount" -quiet; fi
  if [[ ! -e "$mount/$app" ]]; then rm -rf "$scratch"; fi
}
trap cleanup EXIT
mkdir -p "$mount" "$scratch/zip"
hdiutil verify release/InkPage-PDF-*-mac-universal.dmg
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" release/InkPage-PDF-*-mac-universal.dmg
ditto -x -k release/InkPage-PDF-*-mac-universal.zip "$scratch/zip"
for path in "$source_app" "$mount/$app" "$scratch/zip/$app"; do
  codesign --verify --strict --deep "$path"
  archs="$(lipo -archs "$path/Contents/MacOS/InkPage PDF")"
  [[ " $archs " == *" arm64 "* && " $archs " == *" x86_64 "* ]]
  cmp "$source_app/Contents/MacOS/InkPage PDF" "$path/Contents/MacOS/InkPage PDF"
  cmp "$source_app/Contents/Resources/app.asar" "$path/Contents/Resources/app.asar"
done
echo "PASS  Universal app, DMG, ZIP and embedded signatures"
INKPAGE_EXECUTABLE="$mount/$app/Contents/MacOS/InkPage PDF" INKPAGE_RESULTS=test-results/dmg node tests/desktop.mjs
