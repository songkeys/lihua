#!/usr/bin/env python3
"""typed.py <words> <question> -- <command>…: runs a command at a terminal of its own, and types the words at its question."""
import os, pty, sys, time

words, question = sys.argv[1].encode(), sys.argv[2].encode()
command = sys.argv[sys.argv.index("--") + 1:]
pid, at = pty.fork()
if pid == 0:
    os.execvp(command[0], command)
said, typed = b"", False
while True:
    try:
        piece = os.read(at, 65536)
    except OSError:
        break
    if not piece:
        break
    said += piece
    sys.stdout.buffer.write(piece)
    sys.stdout.flush()
    if not typed and question in said:
        time.sleep(0.5)
        os.write(at, words + b"\r")
        typed = True
sys.exit(os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]))
