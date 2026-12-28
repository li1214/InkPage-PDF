#!/usr/bin/env bash
set -euo pipefail

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
tag="v$version"
[[ "$GITHUB_REF" == "refs/tags/$tag" && "$GITHUB_EVENT_NAME" == "push" ]]
[[ "$(git rev-parse HEAD)" == "$GITHUB_SHA" ]]
cd packages
prefix="InkPage-PDF-$version"
files=(
  "$prefix-mac-universal.dmg"
  "$prefix-mac-universal.zip"
  "$prefix-win-x64-setup.exe"
  "$prefix-win-x64.zip"
)
for path in "${files[@]}"; do
  [[ -f "$path" && -s "$path" && ! -L "$path" ]]
done
sha256sum "${files[@]}" | tee SHA256SUMS.txt
files+=(SHA256SUMS.txt)

# Make the release visible only after all five uploaded assets match.
gh release create "$tag" --verify-tag --draft --prerelease \
  --title "InkPage PDF $version · 公开预览版" --notes-file ../docs/PREVIEW.md \
  "${files[@]}"
release_id="$(gh api "repos/$GITHUB_REPOSITORY/releases" | \
  jq -er --arg tag "$tag" '.[] | select(.tag_name==$tag and .draft) | .id')"
gh api "repos/$GITHUB_REPOSITORY/releases/$release_id/assets" > ../uploaded.json
for path in "${files[@]}"; do
  actual="$(jq -er --arg name "$path" '.[] | select(.name==$name and .state=="uploaded") | .digest' ../uploaded.json)"
  expected="sha256:$(sha256sum "$path" | cut -d ' ' -f 1)"
  [[ "$actual" == "$expected" ]] || { echo "Checksum mismatch for $path" >&2; exit 1; }
  echo "Verified $path"
done
gh api --method PATCH "repos/$GITHUB_REPOSITORY/releases/$release_id" -F draft=false -F prerelease=true \
  --jq '.html_url'
