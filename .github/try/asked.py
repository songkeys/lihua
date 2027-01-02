"""Stands in for an assistant's app on Windows: says which link opened it."""
import os, sys, urllib.parse
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "asked.txt"), "w", encoding="utf-8").write(urllib.parse.unquote(sys.argv[1]))
