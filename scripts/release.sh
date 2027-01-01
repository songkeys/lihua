#!/bin/bash
# Releases Lihua in two steps, so that one can try it before anybody else has it:
#
#   scripts/release.sh draft <notes.md>   signs what GitHub built of the newest commit, and puts it there as a draft
#   scripts/release.sh publish            lets everybody have that. What is installed gets it by itself within hours
#
# The version is the one in nsh.json. It takes a Mac with a Developer ID certificate, a login for notarytool (xcrun
# notarytool store-credentials), the secret half of nsh.json's updater.publicKey in the keychain, and jq, rsvg-convert,
# uvx and gh.
set -euo pipefail
cd "$(dirname "$0")/.."

team=${LIHUA_TEAM:-SQNP6F399V}
notary=${LIHUA_NOTARY:-TalkKeepCN}
repo=$(jq -r .updater.github nsh.json)
version=$(jq -r .version nsh.json)
tag=v$version
out=.nsh/release/$version
app=$out/Lihua.app
dmg=$out/Lihua.dmg

die() { echo "release: $*" >&2; exit 1; }
step() { printf '\n==> %s\n' "$*"; }

notarize() {
  local answer
  answer=$(xcrun notarytool submit "$1" --keychain-profile "$notary" --wait --output-format json)
  [ "$(jq -r .status <<<"$answer")" = Accepted ] && return
  xcrun notarytool log "$(jq -r .id <<<"$answer")" --keychain-profile "$notary" >&2
  die "Apple does not take $1"
}

# What happens to it on a Mac that has never seen it.
check() {
  local mount verdict
  spctl --assess --type open --context context:primary-signature "$dmg" || die "Gatekeeper stops the disk image"
  mount=$(mktemp -d)
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$dmg"
  verdict=$(spctl --assess --type execute -vv "$mount/Lihua.app" 2>&1 || true)
  xcrun stapler validate -q "$mount/Lihua.app" || verdict="it has no ticket"
  hdiutil detach -quiet "$mount"
  rmdir "$mount"
  grep -q "source=Notarized Developer ID" <<<"$verdict" || die "Gatekeeper stops the app: $verdict"
}

draft() {
  local notes=$1 head identity file workflow run archive previous=()
  [ -s "$notes" ] || die "say what is new in a file: $0 draft <notes.md>"
  [ -z "$(git status --porcelain)" ] || die "there are changes that are not committed"
  git fetch -q origin main
  head=$(git rev-parse HEAD)
  [ "$head" = "$(git rev-parse origin/main)" ] || die "this is not what is on main"
  for file in Cargo.toml ext/lihua-native/Cargo.toml; do
    grep -qx "version = \"$version\"" "$file" || die "$file has another version than nsh.json"
  done
  [ "$(gh release view "$tag" --repo "$repo" --json isDraft --jq .isDraft 2>/dev/null || echo true)" = true ] ||
    die "$version is out already"
  identity=$(security find-identity -v -p codesigning | sed -n "s/.*\"\(Developer ID Application: .* ($team)\)\"$/\1/p" | head -n 1)
  [ -n "$identity" ] || die "there is no Developer ID certificate of team $team in the keychain"

  step "Waiting until GitHub has tested and built it"
  for workflow in check package; do
    run=$(gh run list --repo "$repo" --commit "$head" --workflow $workflow.yml --limit 1 --json databaseId --jq '.[].databaseId')
    [ -n "$run" ] || die "GitHub has not begun with $workflow.yml"
    gh run watch "$run" --repo "$repo" --interval 30 --exit-status >/dev/null ||
      die "something is wrong with it: https://github.com/$repo/actions/runs/$run"
  done
  rm -rf "$out"
  gh run download "$run" --repo "$repo" --dir "$out/built"
  mv "$out"/built/*/* "$out"
  rm -r "$out/built"
  tar -xzf "$out/Lihua.app.tar.gz" -C "$out"
  rm "$out/Lihua.app.tar.gz"

  step "Signing the app"
  codesign --force --options runtime --timestamp --sign "$identity" "$app/Contents/Resources/nsh/assets/bin/lihua" "$app"
  codesign --verify --deep --strict "$app"

  step "Notarizing the app"
  ditto -c -k --keepParent "$app" "$out/Lihua.zip"
  notarize "$out/Lihua.zip"
  rm "$out/Lihua.zip"
  xcrun stapler staple -q "$app"

  step "Packing the download"
  rsvg-convert art/dmg.svg -o "$out/dmg.png"
  rsvg-convert -z 2 art/dmg.svg -o "$out/dmg@2x.png"
  uvx -q --from dmgbuild==1.6.7 dmgbuild -s scripts/dmg.py -D app="$app" -D background="$out/dmg.png" Lihua "$dmg"
  rm "$out"/dmg*.png
  codesign --sign "$identity" --timestamp "$dmg"
  notarize "$dmg"
  xcrun stapler staple -q "$dmg"
  check

  step "Packing what the installed ones get"
  # The same app for both kinds of Mac.
  COPYFILE_DISABLE=1 tar -czf "$out/Lihua-$version-macos-aarch64.tar.gz" -C "$out" Lihua.app
  cp "$out/Lihua-$version-macos-aarch64.tar.gz" "$out/Lihua-$version-macos-x86_64.tar.gz"
  # Whoever has the release before this one only gets what differs.
  if gh release download --repo "$repo" --pattern 'Lihua-*-*-*.tar.gz' --pattern 'Lihua-*-*-*.zip' --dir "$out/previous" 2>/dev/null; then
    for archive in "$out"/previous/*; do previous+=(--previous "$archive"); done
  fi
  nsh update-manifest "$out"/Lihua-"$version"-*.tar.gz "$out"/Lihua-"$version"-*.zip ${previous[@]+"${previous[@]}"} --out "$out" \
    --key <(security find-generic-password -s "Lihua updates" -a lihua -w) \
    --base-url "https://github.com/$repo/releases/download/$tag"
  # A second Lihua on this Mac could be the one that opens.
  rm -rf "$app" "$out/previous"

  step "Putting it on GitHub, where only we see it"
  gh release delete "$tag" --repo "$repo" --yes 2>/dev/null || true
  gh release create "$tag" --repo "$repo" --draft --target "$head" --title "Lihua $version" --notes-file "$notes"
  # One after the other. Side by side the large ones take the whole line, and GitHub gives up on a small one.
  for file in "$out"/*; do gh release upload "$tag" "$file" --repo "$repo"; done
  diff <(cd "$out" && shasum -a 256 -- * | sort) \
    <(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[] | "\(.digest | ltrimstr("sha256:"))  \(.name)"' | sort) ||
    die "not everything got there as it is here"
}

publish() {
  local file latest=https://github.com/$repo/releases/latest/download
  [ "$(gh release view "$tag" --repo "$repo" --json isDraft --jq .isDraft)" = true ] || die "there is no draft of $version"
  gh release edit "$tag" --repo "$repo" --draft=false --latest
  step "Looking at it as everybody does"
  for file in latest.json latest.json.sig Lihua.dmg Lihua-setup.exe lihua-cli-linux-{x86_64,aarch64}.tar.gz; do
    [ "$(curl -fsSL "$latest/$file" | shasum -a 256)" = "$(shasum -a 256 <"$out/$file")" ] || die "$latest/$file is another one"
    echo "$latest/$file"
  done
}

case "${1:-}" in
  draft) draft "${2:-}" ;;
  publish) publish ;;
  *) die "usage: $0 draft <notes.md> | publish" ;;
esac
