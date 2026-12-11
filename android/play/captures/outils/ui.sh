#!/usr/bin/env bash
# ui.sh : dump the visible UI elements (text/desc + bounds)
A="$HOME/Android/Sdk/platform-tools/adb -s emulator-5580"
$A shell uiautomator dump /sdcard/u.xml >/dev/null 2>&1; $A exec-out cat /sdcard/u.xml | python3 -I -c '
import sys,re,xml.etree.ElementTree as E
r=E.fromstring(sys.stdin.read())
for n in r.iter("node"):
  t=n.get("text") or n.get("content-desc")
  if t or n.get("clickable")=="true": print(repr(t)[:60], n.get("bounds"), "C" if n.get("clickable")=="true" else "")
'
