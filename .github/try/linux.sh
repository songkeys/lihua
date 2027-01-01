#!/bin/bash
# linux.sh <folder with the packages>: installs the one for this Linux, as root in a container or with sudo, and opens it.
set -uo pipefail
got=$(realpath "$1"); out=${2:-$PWD/seen}; mkdir -p "$out"
sudo=; [ "$(id -u)" = 0 ] || sudo=sudo
. /etc/os-release; echo "== $PRETTY_NAME $(uname -m)"
case "$ID" in
  ubuntu | debian)
    export DEBIAN_FRONTEND=noninteractive
    $sudo apt-get update -q >/dev/null
    dpkg-deb --info "$got"/*.deb | sed -n '/^ Package/,$p'
    $sudo apt-get install -yq "$got"/*.deb >/tmp/install.txt 2>&1; echo "installed: $?"; tail -3 /tmp/install.txt
    $sudo apt-get install -yq xvfb xauth dbus-x11 xdotool wmctrl imagemagick openbox adwaita-icon-theme fonts-noto-cjk desktop-file-utils procps python3 python3-gi gir1.2-atspi-2.0 at-spi2-core bc >/dev/null 2>&1
    dpkg -L lihua | grep -v "nsh/assets/" | tail -n +2
    ;;
  fedora | opensuse*)
    [ "$ID" = fedora ] && get="dnf install -yq" || get="zypper -n --no-gpg-checks install"
    $get "$got"/*.rpm >/tmp/install.txt 2>&1; echo "installed: $?"; tail -5 /tmp/install.txt
    [ "$ID" = fedora ] && more="xorg-x11-server-Xvfb xorg-x11-xauth dbus-x11 google-noto-sans-cjk-fonts" || more="xvfb-run dbus-1-x11 google-noto-sans-cjk-fonts"
    $get $more xdotool wmctrl ImageMagick openbox adwaita-icon-theme desktop-file-utils procps-ng python3 >/tmp/more.txt 2>&1 || tail -5 /tmp/more.txt
    rpm -qi lihua; rpm -qR lihua; rpm -ql lihua | grep -v "nsh/assets/"
    ;;
esac
cat /usr/share/applications/*lihua*.desktop; desktop-file-validate /usr/share/applications/*lihua*.desktop
ls -la /usr/bin/ | grep -i lihua
cat >/tmp/look.sh <<X
openbox >/dev/null 2>&1 &
sleep 1
Lihua >"$out/log.txt" 2>&1 &
app=\$!
for _ in \$(seq 40); do xdotool search --name '^Lihua' >/dev/null 2>&1 && break; sleep 0.5; done
sleep 8; wmctrl -l; import -window root "$out/1-greeting.png"
kill -0 \$app && echo "it is open"
ps -o rss= -p \$app | awk '{ printf "%d MB\n", \$1 / 1024 }'
wmctrl -c Lihua; sleep 4
kill -0 \$app 2>/dev/null && echo "it still runs after its window was closed" || echo "it quit with its window"
X
WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 xvfb-run -a -s "-screen 0 1600x1000x24" dbus-run-session -- bash /tmp/look.sh
tail -20 "$out/log.txt"
/usr/lib/*lihua*/nsh/assets/bin/lihua --version
