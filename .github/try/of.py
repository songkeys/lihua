"""of.py <subject>: where that letter is in Lihua's store on this computer."""
import glob, os, sqlite3, sys
for root in (os.environ.get("APPDATA"), os.environ.get("LOCALAPPDATA"), os.path.expanduser("~/Library/Application Support"), os.path.expanduser("~/.local/share")):
    for store in glob.glob(f"{root}/**/lihua.db", recursive=True) if root else []:
        row = sqlite3.connect(f"file:{store}?mode=ro", uri=True).execute("select place, unread from threads where subject = ?", (sys.argv[1],)).fetchone()
        if row: print(row[0] + (", unread" if row[1] else ", read")); sys.exit()
print("nowhere")
