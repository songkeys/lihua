#!/usr/bin/env python3
"""post.py <friend|stranger|code|invitation|machine> <subject>: somebody writes to the invented mailbox that mail.py keeps."""
import smtplib, sys, time
from datetime import datetime, timedelta, timezone
from email.message import EmailMessage
from email.utils import formatdate, make_msgid

kind, subject = sys.argv[1], sys.argv[2]
who, text = {
    "friend": ("Mei Lin <mei@example.org>", "Shall we go up at three? I bring the tea, you bring the cake, as last time."),
    "stranger": (f"Jonas Weber <jonas.{int(time.time())}@example.net>", "I was in the audience last week, and one of your slides has not left me since."),
    "code": ("Paper Boat <no-reply@paperboat.example>", "Your verification code is 482913. It works for ten minutes."),
    "invitation": ("Mei Lin <mei@example.org>", "Plans for spring, at the usual table."),
    "machine": ("GitHub <noreply@github.com>", "A third-party application was added to your account."),
}[kind]
letter = EmailMessage()
letter["From"], letter["To"], letter["Subject"] = who, "Anna <anna@example.test>", subject
letter["Date"], letter["Message-ID"] = formatdate(localtime=True), make_msgid(domain="example.org")
if kind in ("code", "machine"):
    letter["Auto-Submitted"] = "auto-generated"
letter.set_content(text)
if kind == "invitation":
    start = (datetime.now(timezone.utc) + timedelta(days=2)).replace(minute=0, second=0, microsecond=0)
    at = lambda when: when.strftime("%Y%m%dT%H%M%SZ")
    letter.add_alternative("\r\n".join([
        "BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Example//Calendar//EN", "METHOD:REQUEST", "BEGIN:VEVENT",
        f"UID:{int(time.time())}@example.org", f"DTSTAMP:{at(datetime.now(timezone.utc))}", f"DTSTART:{at(start)}",
        f"DTEND:{at(start + timedelta(hours=1))}", f"SUMMARY:{subject}", "SEQUENCE:0", "STATUS:CONFIRMED",
        "ORGANIZER;CN=Mei Lin:mailto:mei@example.org",
        "ATTENDEE;CN=Anna;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:anna@example.test", "END:VEVENT", "END:VCALENDAR", "",
    ]), subtype="calendar", params={"method": "REQUEST"})
# Python would look up what this machine is called, and macOS asks the user about that.
with smtplib.SMTP("127.0.0.1", 3025, local_hostname="localhost") as post:
    post.send_message(letter)
print(f"sent ({kind}): {subject}")
