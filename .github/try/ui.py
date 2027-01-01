#!/usr/bin/env python3
"""Sees and presses what the app shows, by what it tells a screen reader.

ui.py wait <name> [seconds]   until something has a name that begins so
ui.py press <name>            presses it
ui.py fill <name> <text>      writes into the field of that name, with the keyboard
ui.py names                   everything there is
"""
import subprocess, sys, time
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

def walk(one, depth=0):
    yield one, depth
    for i in range(one.get_child_count()):
        child = one.get_child_at_index(i)
        if child:
            yield from walk(child, depth + 1)

def apps():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app and "lihua" in (app.get_name() or "").lower():
            yield app

def find(name):
    """What can be pressed and is called exactly so, or else what begins so."""
    begins = None
    for app in apps():
        for one, _ in walk(app):
            has = one.get_name() or ""
            action = one.get_action_iface() if has.startswith(name) else None
            if action and action.get_n_actions():
                if has == name:
                    return one
                begins = begins or one
    return begins

def field(name):
    for app in apps():
        for one, _ in walk(app):
            if (one.get_name() or "") == name and one.get_state_set().contains(Atspi.StateType.EDITABLE):
                return one

what, name = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else ""
if what == "names":
    for app in apps():
        for one, depth in walk(app):
            print("  " * depth + (one.get_role_name() or "?"), "|", one.get_name() or "")
    sys.exit()
seconds = float(sys.argv[3]) if what == "wait" and len(sys.argv) > 3 else 12
until = time.time() + seconds
while not (one := (field if what == "fill" else find)(name)):
    if time.time() > until:
        sys.exit(f"nothing is called '{name}'")
    time.sleep(0.5)
if what == "press":
    action = one.get_action_iface()
    print("pressed" if action and action.do_action(0) else "cannot be pressed", f"'{one.get_name()}'")
elif what == "fill":
    at = one.get_component_iface().get_extents(Atspi.CoordType.WINDOW)
    window = subprocess.run("xdotool search --onlyvisible --name '^Lihua' | tail -1", shell=True, capture_output=True, text=True).stdout.strip()
    where = dict(l.split("=") for l in subprocess.run(["xdotool", "getwindowgeometry", "--shell", window], capture_output=True, text=True).stdout.split())
    subprocess.run(["xdotool", "mousemove", str(int(where["X"]) + at.x + at.width // 2), str(int(where["Y"]) + at.y + at.height // 2), "click", "1"])
    time.sleep(0.4)
    subprocess.run(["xdotool", "key", "ctrl+a"]); subprocess.run(["xdotool", "type", "--delay", "15", sys.argv[3]])
    time.sleep(0.5)
    text = one.get_text_iface()
    print(f"filled '{name}':", Atspi.Text.get_text(text, 0, -1) if text else "unknown")
else:
    print("there is", f"'{one.get_name()}'")
