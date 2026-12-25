"""Writes the version of the next release into Cargo.toml and Cargo.lock.

  python -X utf8 scripts/set-version.py v0.9.0
  python -X utf8 scripts/set-version.py v0.9.0 --scoop-hash <sha256 of WinRust.exe>   points bucket/winrust.json at that release instead
"""
import argparse, json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def edit(name, pattern, new):
    path = ROOT / name
    with open(path, encoding='utf-8', newline='') as f:
        text = f.read()
    text, n = re.subn(pattern, lambda m: m[1] + new + m[2], text, count=1, flags=re.M)
    if not n:
        sys.exit(f'{name}: no version to replace')
    with open(path, 'w', encoding='utf-8', newline='') as f:
        f.write(text)


def main():
    p = argparse.ArgumentParser()
    p.add_argument('version')
    p.add_argument('--scoop-hash')
    a = p.parse_args()
    if not re.fullmatch(r'v\d{1,5}\.\d{1,5}\.\d{1,5}', a.version):
        sys.exit('the version must look like v0.9.0')
    number = a.version[1:]
    if a.scoop_hash is None:
        edit('Cargo.toml', r'^(version = ")[^"]*(")', number)
        edit('Cargo.lock', r'^(name = "plugin-launcher"\r?\nversion = ")[^"]*(")', number)
        return
    if not re.fullmatch(r'[0-9a-f]{64}', a.scoop_hash):
        sys.exit('--scoop-hash must be 64 lower-case hex digits')
    edit('bucket/winrust.json', r'^(\s*"version": ")[^"]*(")', number)
    edit('bucket/winrust.json', r'(/releases/download/)[^/]+(/)', a.version)
    edit('bucket/winrust.json', r'^(\s*"hash": ")[^"]*(")', a.scoop_hash)
    json.loads((ROOT / 'bucket/winrust.json').read_text(encoding='utf-8'))


main()
