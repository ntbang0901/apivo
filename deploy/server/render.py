#!/usr/bin/env python3
"""Fills in compose.template.yaml for one release.

Usage: render.py <version> <download URL of the folder with the programs> <folder holding them> <out file>
"""
import hashlib
import pathlib
import re
import sys


def render(version: str, base_url: str, programs: pathlib.Path) -> str:
    text = (pathlib.Path(__file__).parent / 'compose.template.yaml').read_text()
    values = {'VERSION': version, 'BASE_URL': base_url.rstrip('/')}
    for arch in ('amd64', 'arm64'):
        program = programs / f'apivo-server-linux-{arch}'
        values[f'SHA256_{arch.upper()}'] = hashlib.sha256(program.read_bytes()).hexdigest()
    sums = values['SHA256_AMD64'] + values['SHA256_ARM64']
    values['BUILD'] = hashlib.sha256(sums.encode()).hexdigest()[:12]
    for name, value in values.items():
        text = text.replace(f'@{name}@', value)
    left = re.findall(r'@[A-Z0-9_]+@', text)
    if left:
        raise SystemExit(f'no value for {sorted(set(left))}')
    return text


if __name__ == '__main__':
    version, base_url, programs, out = sys.argv[1:]
    pathlib.Path(out).write_text(render(version, base_url, pathlib.Path(programs)))
