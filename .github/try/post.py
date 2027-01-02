#!/usr/bin/env python3
"""post.py <friend|stranger|code|later|invitation|cancel|machine> <subject>: somebody writes to the invented mailbox that mail.py keeps.
MAILBOX in the environment is another name than anna. `later` belongs to the last code without having one, and `cancel` calls off the meeting of the last invitation."""
import json, os, smtplib, sys, tempfile, time
from datetime import datetime, timedelta, timezone
from email.message import EmailMessage
from email.utils import formatdate, make_msgid

kind, subject = sys.argv[1], sys.argv[2]
mailbox = os.environ.get("MAILBOX", "anna")
who, text = {
    "friend": ("Mei Lin <mei@example.org>", "Shall we go up at three? I bring the tea, you bring the cake, as last time."),
    "stranger": (f"Jonas Weber <jonas.{int(time.time())}@example.net>", "I was in the audience last week, and one of your slides has not left me since."),
    "code": ("Paper Boat <no-reply@paperboat.example>", "Your verification code is 482913. It works for ten minutes."),
    "later": ("Paper Boat <no-reply@paperboat.example>", "Somebody has signed in with it. If that was not you, tell us."),
    "invitation": ("Mei Lin <mei@example.org>", "Plans for spring, at the usual table."),
    "cancel": ("Mei Lin <mei@example.org>", "The table is taken after all."),
    "machine": ("GitHub <noreply@github.com>", "A third-party application was added to your account."),
}[kind]
letter = EmailMessage()
letter["From"], letter["To"], letter["Subject"] = who, f"{mailbox.title()} <{mailbox}@example.test>", subject
letter["Date"], letter["Message-ID"] = formatdate(localtime=True), make_msgid(domain="example.org")
if kind in ("code", "later", "machine"):
    letter["Auto-Submitted"] = "auto-generated"
letter.set_content(text)
kept = os.path.join(tempfile.gettempdir(), f"last-{'code' if kind in ('code', 'later') else 'invitation'}.json")
if kind in ("code", "invitation"):
    json.dump([f"{int(time.time())}@example.org", letter["Message-ID"]], open(kept, "w"))
if kind in ("later", "cancel"):
    letter["In-Reply-To"] = letter["References"] = json.load(open(kept))[1]
if kind in ("invitation", "cancel"):
    uid, off = json.load(open(kept))[0], kind == "cancel"
    start = (datetime.now(timezone.utc) + timedelta(days=2)).replace(minute=0, second=0, microsecond=0)
    at = lambda when: when.strftime("%Y%m%dT%H%M%SZ")
    letter.add_alternative("\r\n".join([
        "BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Example//Calendar//EN", f"METHOD:{'CANCEL' if off else 'REQUEST'}", "BEGIN:VEVENT",
        f"UID:{uid}", f"DTSTAMP:{at(datetime.now(timezone.utc))}", f"DTSTART:{at(start)}",
        f"DTEND:{at(start + timedelta(hours=1))}", f"SUMMARY:{subject}", f"SEQUENCE:{int(off)}", f"STATUS:{'CANCELLED' if off else 'CONFIRMED'}",
        "ORGANIZER;CN=Mei Lin:mailto:mei@example.org",
        f"ATTENDEE;CN={mailbox.title()};PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:{mailbox}@example.test", "END:VEVENT", "END:VCALENDAR", "",
    ]), subtype="calendar", params={"method": "CANCEL" if off else "REQUEST"})
# Python would look up what this machine is called, and macOS asks the user about that.
with smtplib.SMTP("127.0.0.1", 3025, local_hostname="localhost") as post:
    post.send_message(letter)
print(f"sent ({kind}): {subject}")
