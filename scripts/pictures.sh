#!/bin/sh
# Takes the pictures of the README again. Needs ImageMagick and cwebp: brew install imagemagick webp
set -e
cd "$(dirname "$0")/.."

rm -rf .nsh/readme
mkdir -p .nsh/readme docs/images

# A time zone where it is that hour now.
zone() {
  ahead=$((($1 - $(date -u +%-H) + 36) % 24 - 12))
  if [ $ahead -gt 0 ]; then echo "Etc/GMT-$ahead"; else echo "Etc/GMT+$((-ahead))"; fi
}

# Each with a mailbox of its own, in its language and with nothing read yet. The light on the desk follows the hour.
for look in "en light" "en dark" "zh light" "zh dark"; do
  case $look in *light) hour=10 ;; *) hour=20 ;; esac
  TZ=$(zone $hour) LIHUA_DATA_DIR=$(mktemp -d) \
    nsh test pictures/readme.test.tsx --target macos --headless --filter "$look"
done
for picture in .nsh/readme/*.png; do
  # The window is not in front of anybody while it is pictured, so its buttons are grey.
  magick "$picture" -strokewidth 1 -stroke '#0000001f' \
    -fill '#ff5f57' -draw 'circle 34,52 34,38.5' \
    -fill '#febc2e' -draw 'circle 80,52 80,38.5' \
    -fill '#28c840' -draw 'circle 126,52 126,38.5' "$picture"
  cwebp -quiet -q 86 "$picture" -o "docs/images/$(basename "$picture" .png).webp"
done
