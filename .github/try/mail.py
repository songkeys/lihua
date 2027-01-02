#!/usr/bin/env python3
"""An invented mailbox on this machine, kept by GreenMail.

mail.py start <greenmail.jar>          until it answers
mail.py send <subject> <text> [file]   somebody writes to it
mail.py wait <subject> [folder]        until a letter is there, and what is in it
mail.py folders
"""
import email, email.policy, hashlib, imaplib, mimetypes, os, smtplib, subprocess, sys, time
from email.message import EmailMessage
from email.utils import formatdate, make_msgid

ME, PASSWORD = "anna@example.test", "paper-boat"

def imap():
    box = imaplib.IMAP4("127.0.0.1", 3143)
    box.login(ME, PASSWORD)
    return box

what, rest = sys.argv[1], sys.argv[2:]
if what == "start":
    home = os.environ.get("JAVA_HOME_21_X64") or os.environ.get("JAVA_HOME_17_X64") or os.environ.get("JAVA_HOME_21_arm64")
    java = os.path.join(home, "bin", "java") if home else "java"
    apart = {"creationflags": 0x00000008 | 0x00000200} if os.name == "nt" else {"start_new_session": True}
    subprocess.Popen(
        [java, "-Dgreenmail.setup.test.smtp", "-Dgreenmail.setup.test.imap", "-Dgreenmail.hostname=127.0.0.1",
         f"-Dgreenmail.users=anna:{PASSWORD}@example.test", "-Dgreenmail.users.login=email", "-jar", rest[0]],
        stdin=subprocess.DEVNULL, stdout=open("greenmail.log", "w"), stderr=subprocess.STDOUT, **apart)
    for _ in range(60):
        try:
            print("the mail server answers:", imap().list()[1]); break
        except Exception as e:
            why = e; time.sleep(0.5)
    else:
        sys.exit(f"it does not answer: {why}")
elif what == "send":
    letter = EmailMessage()
    letter["From"], letter["To"], letter["Subject"] = "Mei Lin <mei@example.org>", ME, rest[0]
    letter["Date"], letter["Message-ID"] = formatdate(localtime=True), make_msgid(domain="example.org")
    letter.set_content(rest[1])
    if len(rest) > 2:
        kind = (mimetypes.guess_type(rest[2])[0] or "application/octet-stream").split("/")
        data = open(rest[2], "rb").read()
        letter.add_attachment(data, maintype=kind[0], subtype=kind[1], filename=os.path.basename(rest[2]))
        print("attached:", hashlib.sha256(data).hexdigest()[:16])
    with smtplib.SMTP("127.0.0.1", 3025) as post:
        post.send_message(letter)
    print("sent:", rest[0])
elif what == "wait":
    subject, folder = rest[0], rest[1] if len(rest) > 1 else "INBOX"
    until = time.time() + 25
    while time.time() < until:
        box = imap()
        if box.select(f'"{folder}"', readonly=True)[0] == "OK":
            for number in reversed(box.search(None, "ALL")[1][0].split()):
                letter = email.message_from_bytes(box.fetch(number, "(BODY.PEEK[])")[1][0][1], policy=email.policy.default)
                if letter["Subject"] == subject:
                    print(f"in {folder}: {letter['From']} -> {letter['To']}: {letter['Subject']} | {letter['Date']}")
                    for part in letter.walk():
                        if part.is_multipart(): continue
                        data = part.get_payload(decode=True) or b""
                        shown = data.decode("utf-8", "replace").strip()[:160].replace("\n", " / ") if part.get_content_type() == "text/plain" else ""
                        print(f"  {part.get_content_type()} {part.get_filename() or ''} {len(data)} bytes {hashlib.sha256(data).hexdigest()[:16]} {shown}")
                    sys.exit()
        box.logout(); time.sleep(1)
    sys.exit(f"no letter '{subject}' came to {folder}")
elif what == "folders":
    box = imap()
    for line in box.list()[1]:
        name = line.decode().split(' "." ')[-1].strip('"')
        ok, count = box.select(f'"{name}"', readonly=True)
        print(f"{name}: {count[0].decode() if ok == 'OK' else ok}")
