#!/usr/bin/env python3
"""Create, build, pack and verify NOTE development apps."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from abi import ABI_NAME, CALL_SIZE, MAX_ENTRY_BYTES, MAX_HEAP_BYTES, MAX_WASM_PAGES
from build import SDK, check_loader, require_file


TARGETS = {'elf': 'xtensa-esp32s3-none-elf', 'wasm': 'wasm32-unknown-unknown'}
SERVICE_TEMPLATES = ('course', 'sync', 'device')
TEMPLATES = ('lvgl', 'pixels', *SERVICE_TEMPLATES)
SOURCE_SUFFIXES = ('.c', '.cc', '.cpp', '.cxx', '.S')
WASM_PAGE = 65536
DEFAULT_HEAP = 262144
DEFAULT_STACK = 32768
PAYLOADS = {'elf': 'note_app.app.elf', 'wasm': 'note_app.wasm'}
RUST_RUNTIME_SOURCES = ('Cargo.toml', 'src/lib.rs', 'src/heap.rs', 'src/services.rs', 'src/icons.rs')
C_RUNTIME_SOURCES = ('note_app.c', 'note_app_services.c')
LANGUAGES = ('rust', 'c', 'cpp')
TOOLCHAINS = json.loads((SDK / 'sdk-lock.json').read_text(encoding='utf-8'))
DEFAULT_LANGUAGE = 'rust' if (SDK / 'rust').is_dir() else 'cpp'


def run(command, **kwargs):
    return subprocess.run([str(arg) for arg in command], check=True, text=True, **kwargs)


def native_toolchain(args):
    idf = shutil.which('idf.py')
    if not idf or not os.environ.get('IDF_PATH'):
        raise ValueError('请先激活 ESP-IDF 5.5.6')
    loader = args.loader_dir and args.loader_dir.resolve()
    bundled = SDK / 'third_party/elf_loader'
    loader = check_loader(loader or (bundled if bundled.is_dir() else None))
    print(run([idf, '--version'], capture_output=True).stdout.strip(), flush=True)
    print(f'ELF Loader {loader}', flush=True)
    return idf, loader


def wasm_clang(args):
    if args.emsdk is None:
        raise ValueError('请激活 Emscripten SDK，或通过 --emsdk 指定其安装目录')
    bin_dir = args.emsdk.resolve() / 'upstream/bin'
    suffix = '.exe' if os.name == 'nt' else ''
    clang = require_file(bin_dir / f'clang{suffix}', '缺少 Emscripten SDK 的 Clang')
    require_file(bin_dir / f'clang++{suffix}', '缺少 Emscripten SDK 的 Clang++')
    require_file(bin_dir / f'wasm-ld{suffix}', '缺少 Emscripten SDK 的 wasm-ld')
    return clang


def rust_toolchain(args):
    rust_dir = args.rust_dir
    if rust_dir is None:
        rustup = shutil.which('rustup')
        if rustup:
            found = subprocess.run([rustup, 'which', '--toolchain', 'esp', 'rustc'],
                                   capture_output=True, text=True)
            if found.returncode == 0:
                rust_dir = Path(found.stdout.strip()).parent.parent
    if rust_dir is None:
        raise ValueError('请用 espup 安装 esp 工具链，或通过 --rust-dir 指定 ESP Rust 工具链目录')
    rustc = require_file(rust_dir / 'bin/rustc', '缺少 ESP Rust 编译器')
    cargo = require_file(rust_dir / 'bin/cargo', '缺少 ESP Rust Cargo')
    sysroot = Path(run([rustc, '--print', 'sysroot'], capture_output=True).stdout.strip())
    require_file(sysroot / 'lib/rustlib/src/rust/library/Cargo.lock', '缺少同版本 rust-src')
    supported = run([rustc, '--print', 'target-list'], capture_output=True).stdout.splitlines()
    for target in selected(args):
        if TARGETS[target] not in supported:
            raise ValueError(f'{rustc} 不支持 {TARGETS[target]}，请使用 ESP Rust')
    print(run([rustc, '--version'], capture_output=True).stdout.strip(), flush=True)
    return rustc.resolve(), cargo.resolve()


def selected(args):
    return tuple(TARGETS) if args.target == 'both' else (args.target,)


def doctor(args):
    if 'elf' in selected(args):
        native_toolchain(args)
        tools = ('as', 'objcopy') if args.language == 'rust' else ('gcc', 'g++', 'objcopy')
        if any(not shutil.which(f'xtensa-esp32s3-elf-{tool}') for tool in tools):
            raise ValueError('请先激活 ESP-IDF 的 Xtensa GNU 工具链')
        try:
            import elftools  # noqa: F401
        except ImportError as error:
            raise ValueError('请使用 ESP-IDF Python 环境中的 pyelftools 构建原生应用') from error
    if args.language == 'rust':
        rustc, _ = rust_toolchain(args)
        host_libdir = Path(run([rustc, '--print', 'target-libdir'], capture_output=True).stdout.strip())
        if not any(library.is_file() for library in host_libdir.glob('libstd-*.rlib')):
            raise ValueError(f'缺少 ESP Rust 宿主标准库（{host_libdir}）。请安装同版本的宿主 rust-std 组件')
        print(f'ESP Rust host std: {host_libdir}')
    elif 'wasm' in selected(args):
        print(run([wasm_clang(args), '--version'], capture_output=True).stdout.splitlines()[0])

    if 'wasm' in selected(args):
        node = shutil.which('node')
        if not node:
            raise ValueError('打包和离线验包需要 Node.js 20 或更新版本')
        version = run([node, '--version'], capture_output=True).stdout.strip()
        match = re.match(r'^v(\d+)\.', version)
        if not match or int(match.group(1)) < 20:
            raise ValueError(f'打包和离线验包需要 Node.js 20 或更新版本（当前 {version}）')
        print(f'Node.js {version}')


def new(args):
    destination = args.project.resolve()
    if destination.exists() and (not destination.is_dir() or any(destination.iterdir())):
        raise ValueError(f'请选择空的工程目录：{destination}')
    template = args.template or ('pixels' if args.language == 'rust' else 'lvgl')
    if args.language == 'rust':
        if template not in ('pixels', *SERVICE_TEMPLATES):
            raise ValueError('Rust 请使用 pixels、course、sync 或 device 模板')
        shutil.copytree(SDK / 'templates' / template, destination, dirs_exist_ok=True)
        if template in SERVICE_TEMPLATES:
            shutil.copytree(SDK / 'templates/shared', destination, dirs_exist_ok=True)
        for source in RUST_RUNTIME_SOURCES:
            target = destination / 'sdk' / source
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(SDK / 'rust' / source, target)
        print(f'已创建 {destination}，在 src/lib.rs 编辑应用逻辑')
        return
    if template != 'lvgl':
        raise ValueError('C/C++ 请使用 lvgl 模板')
    shutil.copytree(SDK / 'cpp/lvgl', destination, dirs_exist_ok=True)
    if args.language == 'cpp':
        (destination / 'src/demo.c').rename(destination / 'src/demo.cc')
    print(f'已创建 {destination}，请把 LVGL 9.6 源码放在 vendor/lvgl 或使用 --dependency lvgl=路径')


def write_if_changed(path, source):
    if not path.is_file() or path.read_text() != source:
        path.write_text(source)


def project_config(project):
    path = project / 'note-app.json'
    config = json.loads(path.read_text(encoding='utf-8')) if path.exists() else {}
    allowed = {'heap_bytes', 'wasm_stack_bytes', 'wasm_memory_bytes',
               'source_dirs', 'include_dirs', 'defines', 'dependencies'}
    if not isinstance(config, dict) or config.keys() - allowed:
        raise ValueError(f'{path} 包含无效字段')
    heap = config.setdefault('heap_bytes', DEFAULT_HEAP)
    stack = config.setdefault('wasm_stack_bytes', DEFAULT_STACK)
    if type(heap) is not int or not 0 <= heap <= MAX_HEAP_BYTES:
        raise ValueError(f'{path} 的 heap_bytes 需为 0–{MAX_HEAP_BYTES}')
    if type(stack) is not int or not 16384 <= stack <= 131072 or stack % 16:
        raise ValueError(f'{path} 的 wasm_stack_bytes 需为 16384–131072 之间且按 16 字节对齐')
    required = heap + stack + CALL_SIZE
    memory = config.setdefault('wasm_memory_bytes', ((required + 2 * WASM_PAGE - 1) // WASM_PAGE) * WASM_PAGE)
    maximum = MAX_WASM_PAGES * WASM_PAGE
    if type(memory) is not int or not required <= memory <= maximum or memory % WASM_PAGE:
        raise ValueError(f'{path} 的 wasm_memory_bytes 需为 {required}–{maximum} 之间且按 64 KiB 对齐')
    return config


def c_inputs(project, config, overrides):
    dependency_paths = config.get('dependencies', {})
    if (not isinstance(dependency_paths, dict) or
        any(not re.fullmatch(r'[A-Za-z][A-Za-z0-9_-]*', name) or not isinstance(path, str)
            for name, path in dependency_paths.items())):
        raise ValueError('dependencies 需要声明为名称到源码目录的映射')
    dependencies = {name: project / path for name, path in dependency_paths.items()}
    for override in overrides:
        name, separator, path = override.partition('=')
        if not separator or name not in dependencies or not path:
            raise ValueError(f'依赖参数需要已声明的名称和目录：{override}')
        dependencies[name] = Path(path).resolve()

    def directories(field, default):
        entries = config.get(field, default)
        if not isinstance(entries, list) or any(not isinstance(item, str) or not item for item in entries):
            raise ValueError(f'{field} 需要声明为非空目录字符串的数组')
        paths = []
        for item in entries:
            if item.startswith('@'):
                name, _, tail = item[1:].partition('/')
                if name not in dependencies:
                    raise ValueError(f'{field} 引用了未声明的依赖：{item}')
                path = dependencies[name] / tail
            else:
                path = project / item
            if not path.is_dir():
                raise ValueError(f'缺少 {field} 指定的目录：{path}')
            paths.append(path.resolve())
        return paths

    files = set()
    for path in directories('source_dirs', ['src']):
        files.update(source for source in path.rglob('*') if source.is_file() and source.suffix in SOURCE_SUFFIXES)
    if not files:
        raise ValueError(f'{project} 需要至少一个 C 或 C++ 源文件')
    defines = config.get('defines', [])
    if not isinstance(defines, list) or any(
        not isinstance(item, str) or not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*(?:=[^;\n\r]*)?', item)
        for item in defines
    ):
        raise ValueError('defines 需要使用 NAME 或 NAME=VALUE')
    return sorted(files), directories('include_dirs', ['src']), defines


def build_budget(config):
    return {key: config[key] for key in ('heap_bytes', 'wasm_stack_bytes', 'wasm_memory_bytes')}


def read_metadata(path, config):
    if path.is_file():
        record = json.loads(path.read_text(encoding='utf-8'))
        if (isinstance(record, dict) and record.get('abi') == ABI_NAME and
            record.get('budget') == build_budget(config) and isinstance(record.get('sha256'), dict)):
            return record
    return {'abi': ABI_NAME, 'budget': build_budget(config), 'sha256': {}}


def publish_metadata(output, config, targets):
    path = output / 'note-build.json'
    record = read_metadata(path, config)
    for target in targets:
        name = PAYLOADS[target]
        record['sha256'][name] = hashlib.sha256((output / name).read_bytes()).hexdigest()
    write_if_changed(path, json.dumps(record, indent=2, sort_keys=True) + '\n')


def check_size(payload):
    if payload.stat().st_size > MAX_ENTRY_BYTES:
        raise ValueError(f'{payload.name} 是 {payload.stat().st_size} 字节，单载荷上限 {MAX_ENTRY_BYTES} 字节')
    if payload.suffix == '.wasm':
        node = shutil.which('node')
        if not node:
            raise ValueError('构建后校验 Wasm 需要 Node.js 20 或更新版本')
        run([node, SDK / 'verify.mjs', '--wasm', payload])
    print(f'{hashlib.sha256(payload.read_bytes()).hexdigest()}  {payload} ({payload.stat().st_size} B)', flush=True)


def wasm_link_flags(config):
    memory = config['wasm_memory_bytes']
    return (f'-zstack-size={config["wasm_stack_bytes"]}', f'--initial-memory={memory}',
            f'--max-memory={memory}', '--strip-debug')


def compile_rust(project, output, rustc, cargo, target, config, offline):
    triple = TARGETS[target]
    target_dir = output / 'cargo'
    env = dict(os.environ, RUSTC=str(rustc), RUSTC_BOOTSTRAP='1',
               NOTE_APP_HEAP_BYTES=str(config['heap_bytes']))
    flags = ['-C', 'jump-tables=no']
    crate_type = 'staticlib'
    if target == 'wasm':
        crate_type = 'cdylib'
        flags = [item for option in wasm_link_flags(config) for item in ('-C', f'link-arg={option}')]
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    command = [cargo, 'rustc', '--manifest-path', project / 'Cargo.toml', '--target-dir', target_dir,
               '-Z', 'build-std=core,compiler_builtins', '-Z', 'build-std-features=compiler-builtins-mem',
               '--release', '--locked', '--target', triple, '--lib', '--crate-type', crate_type]
    if offline:
        command.append('--offline')
    if target == 'elf':
        # One LTO unit keeps all app and SDK code in the assembly file.
        command.extend(('--', f'--emit=asm={output / "rust-app.llvm.s"},link', '-C', 'codegen-units=1'))
    run(command, cwd=project, env=env)
    filename = 'libnote_app.a' if target == 'elf' else 'note_app.wasm'
    return require_file(target_dir / triple / 'release' / filename, 'Cargo 未生成应用载荷')


def assemble_native_app(output, work):
    assembler = shutil.which('xtensa-esp32s3-elf-as')
    if not assembler:
        raise ValueError('请先激活 ESP-IDF 的 Xtensa GNU 工具链')
    llvm = require_file(output / 'rust-app.llvm.s', 'Cargo 未生成 Xtensa 汇编')
    source = work / 'rust-app.s'
    file_entry = re.compile(r'^(\s*\.file\s+\d+\s+)"((?:[^"\\]|\\.)*)"\s+"((?:[^"\\]|\\.)*)"(\s*)$')
    lines = []
    for line in llvm.read_text().splitlines():
        # The Xtensa assembler accepts filename-only .file entries and no
        # windowed-ABI CFI. Keep .loc and the generated line table.
        if line.lstrip().startswith('.cfi_'):
            continue
        match = file_entry.fullmatch(line)
        if match:
            directive, directory, filename, spacing = match.groups()
            if directory and not filename.startswith('/'):
                filename = f'{directory}/{filename}'
            line = f'{directive}"{filename}"{spacing}'
        lines.append(line)
    write_if_changed(source, '\n'.join(lines) + '\n')
    # GNU as records the literal ranges consumed by GNU ld when linking
    # through project_elf(). LLVM's Xtensa integrated assembler omits them.
    run([assembler, source, '-o', work / 'rust-app.o'])


def normalize_xtensa_relocations(source, output):
    try:
        from elftools.common.exceptions import ELFError
        from elftools.elf.elffile import ELFFile
        from elftools.elf.relocation import RelocationSection
    except ImportError as error:
        raise ValueError('请使用 ESP-IDF Python 环境中的 pyelftools 构建原生应用') from error

    replacements = []
    try:
        with source.open('rb') as stream:
            elf = ELFFile(stream)
            if (elf.elfclass != 32 or not elf.little_endian or elf['e_machine'] != 'EM_XTENSA' or
                    elf['e_type'] != 'ET_DYN'):
                raise ValueError(f'需要 32 位小端 Xtensa ET_DYN 产物：{source}')
            text = elf.get_section_by_name('.text')
            if not text:
                raise ValueError(f'原生应用缺少代码段：{source}')
            text_end = (text['sh_addr'] + text['sh_size'] + 3) & ~3
            for name in ('.rodata', '.got.loc', '.data', '.data.rel.ro', '.bss'):
                region = elf.get_section_by_name(name)
                if region and region['sh_size'] and region['sh_addr'] < text_end:
                    raise ValueError(f'原生应用 {name} 与 Loader 的代码对齐范围重叠：{source}')
            for section in elf.iter_sections():
                if not isinstance(section, RelocationSection) or not section['sh_flags'] & 2:
                    continue
                data = section.data()
                entry_size = elf.structs.Elf_Rela.sizeof()
                if not section.is_RELA() or section['sh_entsize'] != entry_size or len(data) % entry_size:
                    raise ValueError(f'原生应用重定位表无效：{section.name}')
                kept = bytearray()
                for index, entry in enumerate(section.iter_relocations()):
                    # GNU ld can leave inactive slots. Loader 2.1.0 still
                    # checks their target addresses, including offset zero.
                    if entry['r_info_type'] != 0:  # R_XTENSA_NONE
                        start = index * entry_size
                        kept.extend(data[start:start + entry_size])
                if len(kept) != len(data):
                    replacements.append((section.name, kept))
    except ELFError as error:
        raise ValueError(f'无法读取原生应用 ELF：{source}') from error

    if not replacements:
        shutil.copyfile(source, output)
        return
    objcopy = shutil.which('xtensa-esp32s3-elf-objcopy')
    if not objcopy:
        raise ValueError('请先激活 ESP-IDF 的 Xtensa GNU 工具链')
    with tempfile.TemporaryDirectory(dir=output.parent) as temporary:
        directory = Path(temporary)
        command = [objcopy]
        for index, (name, data) in enumerate(replacements):
            block = directory / f'relocations-{index}'
            block.write_bytes(data)
            command.extend(('--update-section', f'{name}={block}'))
        result = directory / 'application.elf'
        run([*command, source, result])
        result.replace(output)


def build_native(output, source, idf, loader):
    work = output / 'elf-build'
    work.mkdir(exist_ok=True)
    archive = work / 'rust-app.a'
    if not archive.is_file() or archive.read_bytes() != source.read_bytes():
        shutil.copyfile(source, archive)
    assemble_native_app(output, work)
    return link_native(output, work, idf, loader, ['-DNOTE_APP_INPUTS='])


def link_native(output, work, idf, loader, options):
    run([idf, '-C', SDK / 'elf_app', '-B', work, '-DIDF_TARGET=esp32s3',
         f'-DSDKCONFIG={output / "elf-sdkconfig"}', f'-DNOTE_APP_LOADER_DIR={loader}',
         '-DELF_LOADER_KEEP_DEBUG_ELF=ON', *options, 'elf'], env=dict(os.environ, IDF_COMPONENT_MANAGER='0'))
    name = 'note_app.app.elf'
    normalize_xtensa_relocations(work / name, output / name)
    shutil.copyfile(work / f'{name}.debug', output / f'{name}.debug')
    return output / name


def build_rust(args, project, output, config):
    rustc, cargo = rust_toolchain(args)
    if 'elf' in selected(args):
        idf, loader = native_toolchain(args)
    for target in selected(args):
        print(f'构建 {target}（{TARGETS[target]}）', flush=True)
        source = compile_rust(project, output, rustc, cargo, target, config, args.offline)
        if target == 'elf':
            result = build_native(output, source, idf, loader)
        else:
            result = output / source.name
            shutil.copyfile(source, result)
        check_size(result)


def write_cmake_inputs(path, sources, includes, defines):
    fields = {'NOTE_APP_SOURCES': sources, 'NOTE_APP_INCLUDES': includes, 'NOTE_APP_DEFINES': defines}
    lines = []
    for name, values in fields.items():
        elements = []
        for value in values:
            value = value.as_posix() if isinstance(value, Path) else value
            if ']===]' in value or ';' in value:
                raise ValueError(f'CMake 路径或宏含有不受支持的字符：{value}')
            elements.append(f'[===[{value}]===]')
        lines.append(f'set({name} {" ".join(elements)})')
    write_if_changed(path, '\n'.join(lines) + '\n')


def build_wasm_c(args, output, sources, includes, defines, config):
    clang = wasm_clang(args)
    sysroot = args.emsdk.resolve() / 'upstream/emscripten/cache/sysroot'
    libs = sysroot / 'lib/wasm32-emscripten'
    install_hint = '请在 Emscripten SDK 环境运行 embuilder build libc libdlmalloc'
    libc = require_file(libs / 'libc.a', install_hint)
    allocator = require_file(libs / 'libdlmalloc.a', install_hint)
    objects = output / 'wasm-build'
    objects.mkdir(exist_ok=True)
    target_flags = ['--target=wasm32-unknown-unknown', f'--sysroot={sysroot}']
    options = ['-ffreestanding', '-fdata-sections', '-ffunction-sections', '-Os',
               f'-DNOTE_APP_HEAP_BYTES={config["heap_bytes"]}']
    for directory in (SDK, SDK / 'cpp', *includes):
        options.extend(('-I', directory))
    options.extend(f'-D{define}' for define in defines)

    def compile_source(entry):
        index, source = entry
        target = objects / f'{index}.o'
        compiler = clang
        language = []
        if source.suffix == '.c':
            language = ['-std=gnu11']
        elif source.suffix != '.S':
            compiler = clang.with_name(clang.name.replace('clang', 'clang++'))
            language = ['-std=c++17', '-fno-exceptions', '-fno-rtti', '-fno-threadsafe-statics']
        run([compiler, *target_flags, *options, *language, '-c', source, '-o', target])
        return target

    with ThreadPoolExecutor(max_workers=min(os.cpu_count() or 1, 8)) as workers:
        inputs = list(workers.map(compile_source, enumerate([SDK / 'cpp/wasm_memory.c', *sources])))
    result = output / 'note_app.wasm'
    linker_flags = ['-Wl,-z,stack-size=' + str(config['wasm_stack_bytes'])]
    linker_flags.extend(f'-Wl,{option}' for option in wasm_link_flags(config)[1:])
    run([clang, *target_flags, '-nostdlib', '-Wl,--no-entry', '-Wl,--gc-sections',
         '-Wl,--export=note_app_buffer', '-Wl,--export=note_app_run', '-Wl,--export-memory',
         *linker_flags, *inputs, allocator, libc, '-o', result])
    return result


def build_c(args, project, output, config):
    runtime = [require_file(SDK / 'cpp' / name, '当前 SDK 未包含 C/C++ 运行库')
               for name in C_RUNTIME_SOURCES]
    sources, includes, defines = c_inputs(project, config, args.dependency)
    sources = runtime + sources
    if 'elf' in selected(args):
        idf, loader = native_toolchain(args)
        inputs = output / 'app-inputs.cmake'
        write_cmake_inputs(inputs, sources, includes, defines)
        result = link_native(output, output / 'elf-build', idf, loader, [f'-DNOTE_APP_INPUTS={inputs}'])
        check_size(result)
    if 'wasm' in selected(args):
        result = build_wasm_c(args, output, sources, includes, defines, config)
        check_size(result)


def build(args):
    project = args.project.resolve()
    if not project.is_dir():
        raise ValueError(f'工程目录不存在：{project}')
    config = project_config(project)
    output = args.output.resolve() if args.output else project / 'build'
    output.mkdir(parents=True, exist_ok=True)
    compile_project = build_rust if (project / 'Cargo.toml').is_file() else build_c
    compile_project(args, project, output, config)
    publish_metadata(output, config, selected(args))


def verify(args):
    node = shutil.which('node')
    if not node:
        raise ValueError('离线验包需要 Node.js 20 或更新版本')
    run([node, SDK / 'verify.mjs', args.package])


def pack(args):
    build_dir = args.build_dir or args.project / 'build'
    output = args.output or build_dir / 'note_app.zxa'
    config = project_config(args.project)
    record = read_metadata(build_dir / 'note-build.json', config)
    for name in PAYLOADS.values():
        payload = build_dir / name
        if (name not in record['sha256'] or not payload.is_file() or
            hashlib.sha256(payload.read_bytes()).hexdigest() != record['sha256'][name]):
            raise ValueError(f'请先使用当前项目预算重新构建 {name}')
    command = [sys.executable, SDK.parents[1] / 'scripts/note/pack_zxa.py',
               '--id', args.id, '--name', args.name, '--heap-bytes', config['heap_bytes'],
               '--project-dir', args.project,
               '--native', build_dir / PAYLOADS['elf'],
               '--wasm', build_dir / PAYLOADS['wasm']]
    for flag, value in (('--version', args.version), ('--version-code', args.version_code),
                        ('--locale', args.locale),
                        ('--gray-levels', args.gray_levels), ('--orientation', args.orientation)):
        if value is not None:
            command.extend((flag, value))
    run([*command, output])


def add_toolchain_args(parser):
    parser.add_argument('--target', choices=('both', *TARGETS), default='both')
    parser.add_argument('--rust-dir', type=Path, default=os.environ.get('NOTE_RUST_DIR'),
                        help='ESP Rust 工具链目录，默认使用 rustup 的 esp 工具链')
    parser.add_argument('--loader-dir', type=Path, default=os.environ.get('NOTE_LOADER_DIR'),
                        help='解压后的乐鑫 ELF Loader 目录')
    parser.add_argument('--emsdk', type=Path, default=os.environ.get('EMSDK'),
                        help='C/C++ Wasm 的 Emscripten SDK 目录')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', action='version', version=f"NOTE App SDK {TOOLCHAINS['sdk']}")
    commands = parser.add_subparsers(dest='command', required=True)
    create = commands.add_parser('new', help='从模板创建 C、C++ 或 Rust 工程')
    create.add_argument('project', type=Path)
    create.add_argument('--language', choices=LANGUAGES, default=DEFAULT_LANGUAGE)
    create.add_argument('--template', choices=TEMPLATES)
    create.set_defaults(action=new)
    check = commands.add_parser('doctor', help='检查构建、打包和验包所需的工具')
    check.add_argument('--language', choices=LANGUAGES, default=DEFAULT_LANGUAGE)
    add_toolchain_args(check)
    check.set_defaults(action=doctor)
    compile_app = commands.add_parser('build', help='构建 NOTE ELF 和模拟器 Wasm')
    add_toolchain_args(compile_app)
    compile_app.add_argument('project', type=Path)
    compile_app.add_argument('--output', type=Path)
    compile_app.add_argument('--dependency', action='append', default=[], metavar='NAME=PATH',
                             help='覆盖 note-app.json 中声明的 C/C++ 依赖源码目录')
    compile_app.add_argument('--offline', action='store_true', help='仅使用本地 Cargo 缓存')
    compile_app.set_defaults(action=build)
    package_app = commands.add_parser('pack', help='将构建的 NOTE ELF 和模拟器 Wasm 打包为 .zxa')
    package_app.add_argument('project', type=Path)
    package_app.add_argument('--id', required=True, help='应用的稳定 ID')
    package_app.add_argument('--name', required=True, help='应用显示名')
    package_app.add_argument('--version')
    package_app.add_argument('--version-code', type=int)
    package_app.add_argument('--locale', help='默认语言标签')
    package_app.add_argument('--gray-levels', type=int, choices=(2, 4), help='选择整 App 的黑白或四灰')
    package_app.add_argument('--orientation', choices=('portrait', 'landscape', 'both'),
                             help='声明应用支持的屏幕方向，默认为横竖屏均支持')
    package_app.add_argument('--build-dir', type=Path, help='载荷目录，默认使用工程的 build/')
    package_app.add_argument('--output', type=Path, help='新的 .zxa 路径，默认在载荷目录输出')
    package_app.set_defaults(action=pack)
    validate_package = commands.add_parser('verify', help='离线校验 .zxa 并显示包和条目摘要')
    validate_package.add_argument('package', type=Path)
    validate_package.set_defaults(action=verify)
    args = parser.parse_args()
    try:
        args.action(args)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f'NOTE App SDK {args.command} 失败：{error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
