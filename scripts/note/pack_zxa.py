#!/usr/bin/env python3
"""Pack two NOTE development payloads into one ZIP32 Store .zxa."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile


SDK = Path(__file__).resolve().parents[2] / 'tools/note_app_sdk'
sys.path.insert(0, str(SDK))
from abi import ABI_NAME, ABI_VERSION, FRAMEWORK_VERSION, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_HEAP_BYTES, MAX_PACKAGE_BYTES

NATIVE = 'bin/note-s3.elf'
SIMULATOR = 'bin/simulator.wasm'
ICON = 'assets/icon.1bpp'
ICON_SIZE = 48
MAX_ICON_SOURCE_BYTES = 4 * 1024 * 1024
MAX_ICON_SOURCE_SIZE = 1024
VERIFY = SDK / 'verify.mjs'


def read_payload(path):
    with path.open('rb') as stream:
        data = stream.read(MAX_ENTRY_BYTES + 1)
    if len(data) > MAX_ENTRY_BYTES:
        raise ValueError(f'单个条目超过 {MAX_ENTRY_BYTES} B：{path}')
    return data


def read_icon(project):
    if project is None:
        return None
    path = project / 'icon.png'
    if not path.exists() and not path.is_symlink():
        return None
    if not path.is_file():
        raise ValueError(f'图标须为可读的 PNG 文件：{path}')
    try:
        from PIL import Image
    except ImportError as error:
        raise ValueError('转换 icon.png 需要 Pillow，请在同一个 Python 环境安装 Pillow') from error
    if path.stat().st_size > MAX_ICON_SOURCE_BYTES:
        raise ValueError(f'图标超过 4 MiB：{path}')
    try:
        with path.open('rb') as stream:
            with Image.open(stream, formats=('PNG',)) as original:
                if max(original.size) > MAX_ICON_SOURCE_SIZE or getattr(original, 'n_frames', 1) != 1:
                    raise ValueError(f'图标须为两边不超过 1024 像素的静态 PNG：{path}')
                original.verify()
            stream.seek(0)
            with Image.open(stream, formats=('PNG',)) as original:
                foreground = original.convert('RGBA')
    except (OSError, SyntaxError, Image.DecompressionBombError) as error:
        raise ValueError(f'无法读取 PNG 图标：{path}') from error
    background = Image.new('RGBA', foreground.size, 'white')
    background.alpha_composite(foreground)
    scale = ICON_SIZE / max(foreground.size)
    size = tuple(max(1, round(side * scale)) for side in foreground.size)
    image = background.convert('L').resize(size, Image.Resampling.LANCZOS)
    tile = Image.new('L', (ICON_SIZE, ICON_SIZE), 'white')
    tile.paste(image, ((ICON_SIZE - image.width) // 2, (ICON_SIZE - image.height) // 2))
    return tile.point(lambda value: 255 if value >= 128 else 0, mode='1').tobytes()


def pack(args):
    if not 0 <= args.heap_bytes <= MAX_HEAP_BYTES:
        raise ValueError(f'App 实例堆须为 0 至 {MAX_HEAP_BYTES} B')
    payloads = {NATIVE: read_payload(args.native), SIMULATOR: read_payload(args.wasm)}
    icon = read_icon(args.project_dir)
    if icon is not None:
        payloads[ICON] = icon
    if args.project_dir is not None:
        add_assets(args.project_dir / 'assets', payloads)
    manifest = {
        'format': 'zectrix.app', 'format_version': 1, 'id': args.id,
        'name': args.name, 'default_locale': args.locale, 'version': args.version,
        'version_code': args.version_code, 'min_framework': FRAMEWORK_VERSION,
        'abi_version': ABI_VERSION, 'preview_abi': ABI_NAME, 'heap_bytes': args.heap_bytes,
        'gray_levels': args.gray_levels,
        'orientations': ['portrait', 'landscape'] if args.orientation == 'both' else [args.orientation],
        'targets': [{'series': 'note', 'model': 'zectrix-note', 'native': NATIVE, 'simulator': SIMULATOR}],
        'sha256': {name: hashlib.sha256(content).hexdigest() for name, content in payloads.items()},
    }
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, 'w', compression=zipfile.ZIP_STORED, allowZip64=False) as archive:
        archive.writestr(zipfile.ZipInfo('manifest.json'), json.dumps(manifest, ensure_ascii=False, sort_keys=True).encode())
        for name, content in payloads.items():
            archive.writestr(zipfile.ZipInfo(name), content)
    data = buffer.getvalue()
    if len(data) > MAX_PACKAGE_BYTES:
        raise ValueError(f'应用包超过 {MAX_PACKAGE_BYTES} B（含 ZIP 目录）')
    node = shutil.which('node')
    if not node:
        raise ValueError('打包校验需要 Node.js 20 或更新版本')
    with tempfile.TemporaryDirectory(prefix='note-zxa-') as directory:
        candidate = Path(directory) / 'candidate.zxa'
        candidate.write_bytes(data)
        result = subprocess.run([node, str(VERIFY), str(candidate)], capture_output=True, text=True)
        if result.returncode:
            message = result.stderr.strip().removeprefix(f'{candidate}: ')
            raise ValueError(message or '应用包校验失败')
    # Exclusive creation keeps an earlier build available even when the same name is reused.
    stream = args.output.open('xb')
    try:
        with stream:
            stream.write(data)
    except OSError:
        args.output.unlink(missing_ok=True)
        raise
    print(f'{args.output} {len(data)} bytes sha256={hashlib.sha256(data).hexdigest()}')


def add_assets(directory, payloads):
    if directory.is_symlink() or directory.exists() and not directory.is_dir():
        raise ValueError(f'应用资源须位于工程的 assets 目录：{directory}')
    paths = {name.lower() for name in payloads} | {ICON}
    total = sum(map(len, payloads.values()))
    for path in sorted(directory.rglob('*')):
        if path.is_symlink():
            raise ValueError(f'应用资源须使用普通文件：{path}')
        if path.is_dir():
            continue
        name = 'assets/' + path.relative_to(directory).as_posix()
        if len(name) > 128 or any(part.startswith('.') or part.endswith('.') or
                                  not re.fullmatch(r'[a-zA-Z0-9_.-]+', part) for part in name.split('/')):
            raise ValueError(f'应用资源路径无效：{path}')
        if name.lower() in paths:
            raise ValueError(f'应用资源路径重复或保留：{name}')
        if len(payloads) + 2 > MAX_ENTRIES:
            raise ValueError(f'应用包最多包含 {MAX_ENTRIES} 个条目（含清单和载荷）')
        data = read_payload(path)
        total += len(data)
        if total > MAX_PACKAGE_BYTES:
            raise ValueError(f'应用包内容超过 {MAX_PACKAGE_BYTES} B')
        paths.add(name.lower())
        payloads[name] = data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--id', required=True)
    parser.add_argument('--name', required=True)
    parser.add_argument('--native', required=True, type=Path)
    parser.add_argument('--wasm', required=True, type=Path)
    parser.add_argument('--project-dir', type=Path, help='自动收集工程根目录的 icon.png 和 assets/')
    parser.add_argument('--version', default='0.1.0')
    parser.add_argument('--version-code', default=1, type=int)
    parser.add_argument('--heap-bytes', type=int, default=262144, help='应用可向宿主分配的实例堆字节数')
    parser.add_argument('--locale', default='zh-CN')
    parser.add_argument('--gray-levels', default=2, type=int, choices=(2, 4))
    parser.add_argument('--orientation', choices=('portrait', 'landscape', 'both'), default='both',
                        help='声明应用支持的屏幕方向，默认为横竖屏均支持')
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.suffix.lower() != '.zxa':
        parser.error('output must have the .zxa extension')
    try:
        pack(args)
    except (OSError, ValueError) as error:
        parser.exit(1, f'{error}\n')


if __name__ == '__main__':
    main()
