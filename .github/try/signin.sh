#!/bin/bash
# signin.sh <folder> <part>: signs in to a mailbox with the installed app, and then tries one part of it: what came with a
# letter (files), writing one (write), a wrong password and a restart (restart), a computer where nobody has made a
# keyring yet (first), or one without a program for it (none).
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); got=$1; part=$2; out=$PWD/seen; mkdir -p "$out"
python3 "$here/mail.py" start "$got/greenmail.jar"
sheet="$PWD/Tide table.txt"; echo "High tide 07:42, low tide 13:55." >"$sheet"
python3 "$here/mail.py" send 'The signs for the pier' 'Hello Anna, the tide table is attached. Can we meet on Friday? Mei' "$sheet"
# What opens a text here says which one it was.
mkdir -p ~/.local/share/applications
printf '[Desktop Entry]\nType=Application\nName=Probe\nExec=/tmp/probe.sh %%f\nMimeType=text/plain;\n' >~/.local/share/applications/probe.desktop
printf '#!/bin/sh\necho "opened: $1" >>/tmp/opened.txt\n' >/tmp/probe.sh; chmod +x /tmp/probe.sh
update-desktop-database ~/.local/share/applications; xdg-mime default probe.desktop text/plain

cat >/tmp/session.sh <<Y
openbox >/dev/null 2>&1 &
sleep 1
ui() { python3 "$here/ui.py" "\$@"; }
shot() { import -window root "$out/\$1.png"; ui names >"$out/\$1.txt" 2>/dev/null; }
[ $part != none ] && [ $part != first ] && { echo -n session | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1; sleep 1; }
echo "who keeps secrets: \$(busctl --user list 2>/dev/null | grep -c org.freedesktop.secrets)"
Lihua >"$out/log.txt" 2>&1 &
ui press 'Add Email Account…'; sleep 2; shot s1-place
# First the way that is suggested, as far as one gets without a mailbox that lihua.app can reach.
ui press Continue; sleep 4; shot s1-lihua; ui press Back; sleep 1
ui press 'This device'; sleep 1; ui press Continue; sleep 2; shot s1-sheet
ui fill 'My email is' anna@example.test; ui press Continue
ui press 'I know the server addresses'; sleep 1; shot s2-servers
for one in 'Receiving (IMAP) 3143' 'Sending (SMTP) 3025'; do
  name=\${one% *}
  ui fill "\$name Server" localhost; ui fill "\$name Port" \${one##* }
  ui press "\$name Security"; sleep 1; import -window root "$out/s3-\${one##* }.png"; ui press None; sleep 1
done
if [ $part = restart ]; then
  ui fill 'password' wrong; ui press 'Add Account'; sleep 4; shot s5-refused
fi
ui fill 'password' paper-boat; import -window root "$out/s4-filled.png"; ui press 'Add Account'; sleep 5; shot s6-done
if [ $part = first ]; then
  # The system asks for a password for a new keyring: put away once, then answered.
  xdotool key Escape; sleep 3; shot s6-dismissed; grep -iE 'keyring' "$out/s6-dismissed.txt"
  ui press 'Add Account'; sleep 5; xdotool type --delay 30 session; xdotool key Tab; xdotool type --delay 30 session; sleep 0.5; import -window root "$out/s6-again.png"; xdotool key Return; sleep 4; shot s6-done
fi
[ $part = none ] && { grep -iE 'password|keyring|keychain' "$out/s6-done.txt"; pkill -x Lihua; exit; }
ui wait 'Unread, Mei Lin, The signs for the pier' 30; sleep 2; shot s7-inbox
grep -q 'The signs for the pier' "$out/s7-inbox.txt" || { head -60 "$out/s7-inbox.txt"; exit; }
secret-tool search --all service Lihua 2>&1 | grep -v '^secret'

if [ $part = files ]; then
rm -f "$sheet"
echo '== attachments'
ui press 'Unread, Mei Lin, The signs for the pier'; sleep 4; shot s8-letter
grep -iE 'tide|save|reply|write' "$out/s8-letter.txt"
ui press 'Tide table.txt'; sleep 4; import -window root "$out/s9-opened.png"
# Where more than one program can open it, the desktop asks which.
xdotool key Return; sleep 3; import -window root "$out/s9-chosen.png"; cat /tmp/opened.txt; tail -5 "$out/log.txt"
ui press 'Save As…, Tide table.txt'; sleep 3; import -window root "$out/s10-save.png"; xdotool key Return; sleep 3
find ~ /tmp /work -name 'Tide table*' 2>/dev/null | while read -r f; do echo "\$f \$(sha256sum "\$f" | cut -c1-16)"; done
fi
if [ $part = write ]; then
echo '== a letter to herself'
ui press Write; sleep 3; shot s11-write
xdotool type --delay 15 anna@example.test; sleep 1; xdotool key Tab; sleep 1
ui fill Subject 'Friday at the pier'; xdotool key Return; sleep 1
xdotool type --delay 15 'Dear Anna, bring a coat. The tide table is attached.'; sleep 1; import -window root "$out/s12-written.png"
ui press 'Attach Files…'; sleep 3; import -window root "$out/s13-attach.png"
# The first key opens the field for the path, which takes the dialog a moment.
xdotool type /; sleep 1; xdotool key ctrl+a; xdotool type --delay 60 "$sheet"; sleep 1; import -window root "$out/s13-typed.png"; xdotool key Return; sleep 3; shot s14-attached
ui press Send; sleep 3; shot s15-sent
python3 "$here/mail.py" wait 'Friday at the pier'
fi
if [ $part = restart ]; then
echo '== after a restart'
# Closing the window leaves it in the tray.
wmctrl -a Lihua; sleep 1; xdotool key ctrl+q; sleep 4; echo "still running: \$(pgrep -xc Lihua)"
Lihua >"$out/log-again.txt" 2>&1 & sleep 8
dunst >/dev/null 2>&1 & xterm & sleep 2
python3 "$here/mail.py" send 'After the restart' 'Did it have to ask for your password again?'
sleep 5; import -window root "$out/s15-told.png"; pkill -x xterm
ui wait 'Unread, Mei Lin, After the restart' 40; shot s16-restarted
export PATH=\$PATH:/usr/lib/io.github.songkeys.lihua/nsh/assets/bin
lihua status; lihua list; lihua attachment "\$(lihua show "\$(lihua list --ids | tail -1)" | grep -o 'att_[a-z0-9]*' | head -1)"
python3 "$here/mail.py" folders
fi
pkill -x Lihua
Y
[ $part = none ] && ls /usr/share/dbus-1/services | grep -i secret
sudo apt-get install -yq dunst xterm >/dev/null 2>&1
[ $part = none ] || sudo apt-get install -yq gnome-keyring gcr libsecret-tools >/dev/null 2>&1
WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 xvfb-run -a -s "-screen 0 1600x1000x24" dbus-run-session -- bash /tmp/session.sh 2>/dev/null
