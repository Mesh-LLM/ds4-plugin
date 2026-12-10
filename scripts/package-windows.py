#!/usr/bin/env python3
"""Build the native Windows connector archive for the Mesh plugin installer."""
import argparse
import hashlib
import subprocess
import zipfile
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('target', choices=['x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc'])
    target = parser.parse_args().target
    root = Path(__file__).resolve().parent.parent
    version = subprocess.check_output(['rustc', '-vV'], text=True, cwd=root)
    if f'host: {target}' not in version.splitlines():
        parser.error(f'use a native {target} Rust toolchain')
    subprocess.run(['cargo', 'build', '--locked', '--release', '--target', target],
                   check=True, cwd=root)
    binary = root / 'target' / target / 'release' / 'ds4.exe'
    manifest = (root / 'plugin.toml').read_text(encoding='utf-8')
    manifest = manifest.replace('name = "ds4"', 'name = "ds4-plugin"').replace(
        'command = "ds4"', 'command = "ds4-plugin.exe"')
    dist = root / 'dist'
    dist.mkdir(exist_ok=True)
    output = dist / f'ds4-plugin-{target}.zip'
    with zipfile.ZipFile(output, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
        archive.write(binary, 'ds4-plugin/ds4-plugin.exe')
        archive.writestr('ds4-plugin/plugin.toml', manifest)
        for filename in ['LICENSE', 'README.md']:
            archive.write(root / filename, f'ds4-plugin/{filename}')
    digest = hashlib.sha256(output.read_bytes()).hexdigest()
    output.with_suffix('.zip.sha256').write_bytes(f'{digest}  {output.name}\n'.encode('ascii'))


if __name__ == '__main__':
    main()
