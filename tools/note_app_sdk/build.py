"""Shared paths and dependency checks for the NOTE App SDK."""

from pathlib import Path
import re

SDK = Path(__file__).resolve().parent
ROOT = SDK.parents[1]
LOADER_VERSION = '2.1.0'


def require_file(path, hint):
    if not path.is_file():
        raise ValueError(f'{hint} ({path})')
    return path


def check_loader(loader):
    if loader is None:
        raise ValueError(f'请传入 --loader-dir 指向解压后的乐鑫 ELF Loader {LOADER_VERSION}')
    manifest = require_file(loader / 'idf_component.yml', '缺少乐鑫组件清单')
    require_file(loader / 'elf_loader.cmake', '缺少乐鑫 project_elf() 构建脚本')
    if not re.search(rf'^version:\s*{re.escape(LOADER_VERSION)}\s*$', manifest.read_text(), re.MULTILINE):
        raise ValueError(f'此开发套件使用乐鑫 ELF Loader {LOADER_VERSION}')
    return loader
