import {compilePreviewModule} from './app-preview-wasm.js';
import {ABI_NAME, ABI_VERSION, FRAMEWORK_VERSION, MIN_FRAMEWORK_VERSION, MAX_PACKAGE_BYTES, MAX_ENTRY_BYTES,
    MAX_ENTRIES, MAX_HEAP_BYTES} from './app-abi.js';

export const MAX_PACKAGE = MAX_PACKAGE_BYTES;
const APP_ICON = 'assets/icon.1bpp';
const APP_ICON_BYTES = 48 * 48 / 8;
const text = new TextDecoder('utf-8', {fatal: true});

function check(condition, message = '应用包的 ZIP32 目录无效') {
    if (!condition) throw new Error(message);
}

const crcTable = Uint32Array.from({length: 256}, (_, byte) => {
    for (let bit = 0; bit < 8; ++bit) byte = (byte >>> 1) ^ (0xedb88320 & -(byte & 1));
    return byte;
});

export function crc32(bytes) {
    let crc = 0xffffffff;
    for (const byte of bytes) crc = (crc >>> 8) ^ crcTable[(crc ^ byte) & 0xff];
    return (~crc) >>> 0;
}

function directory(bytes) {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const word = offset => view.getUint16(offset, true);
    const dword = offset => view.getUint32(offset, true);
    let end = bytes.length - 22;
    while (end >= Math.max(0, bytes.length - 22 - 65535)) {
        if (dword(end) === 0x06054b50 && end + 22 + word(end + 20) === bytes.length) break;
        --end;
    }
    check(end >= 0 && end >= bytes.length - 22 - 65535);
    const count = word(end + 10);
    const central = dword(end + 16);
    check(word(end + 4) === 0 && word(end + 6) === 0 && word(end + 8) === count);
    check(count > 0 && count <= MAX_ENTRIES && central + dword(end + 12) === end);

    const entries = new Map();
    const ranges = [];
    let position = central;
    for (let index = 0; index < count; ++index) {
        check(position + 46 <= end && dword(position) === 0x02014b50);
        const flags = word(position + 8);
        const crc = dword(position + 16);
        const size = dword(position + 24);
        const nameLength = word(position + 28);
        const local = dword(position + 42);
        const nameStart = position + 46;
        const nameEnd = nameStart + nameLength;
        const next = nameEnd + word(position + 30) + word(position + 32);
        check(next <= end && nameLength <= 128 && word(position + 34) === 0);
        check(size <= MAX_ENTRY_BYTES, '应用包单个条目超过容量上限');
        check((flags & ~0x800) === 0 && word(position + 10) === 0 &&
            dword(position + 20) === size, '应用包必须使用 ZIP32 Store');
        const name = text.decode(bytes.subarray(nameStart, nameEnd));
        const validPath = name.length === nameLength && name.split('/').every(part =>
            part && !part.startsWith('.') && !part.endsWith('.') && !/[^a-zA-Z0-9_.-]/.test(part));
        const key = name.toLowerCase();
        check(validPath && !entries.has(key), '应用包条目路径无效或重复');
        check(local + 30 <= central && dword(local) === 0x04034b50);
        check(word(local + 6) === flags && word(local + 8) === 0 && dword(local + 14) === crc &&
            dword(local + 18) === size && dword(local + 22) === size && word(local + 26) === nameLength);
        const dataStart = local + 30 + nameLength + word(local + 28);
        check(dataStart + size <= central &&
            bytes.subarray(nameStart, nameEnd).every((value, offset) => value === bytes[local + 30 + offset]));
        const content = bytes.subarray(dataStart, dataStart + size);
        check(crc32(content) === crc, `条目校验失败：${name}`);
        entries.set(key, {name, content});
        ranges.push({start: local, end: dataStart + size});
        position = next;
    }
    let localEnd = 0;
    for (const range of ranges.sort((a, b) => a.start - b.start)) {
        check(range.start === localEnd);
        localEnd = range.end;
    }
    check(localEnd === central && position === end);
    return entries;
}

async function digest(bytes) {
    const value = await crypto.subtle.digest('SHA-256', bytes);
    return Array.from(new Uint8Array(value), byte => byte.toString(16).padStart(2, '0')).join('');
}

const version = value => Number.isInteger(value) && value >= 1 && value <= 0x7fffffff;
const label = (value, max) => typeof value === 'string' && value.trim().length > 0 && [...value].length <= max;
export const validAppId = value => typeof value === 'string' && value === value.trim() && value.length <= 96 &&
    /^[a-z0-9]+(?:[.-][a-z0-9]+)*$/.test(value);

export class FrameworkUpdateRequired extends Error {
    constructor() { super('应用需要更新的框架版本'); }
}

export async function readZxa(file, {installedMetadata = false} = {}) {
    check(/\.zxa$/i.test(file.name) && file.size <= MAX_PACKAGE, '请选择 4 MiB 以内的 .zxa 文件');
    check(globalThis.crypto?.subtle, '请使用 HTTPS 或本机地址打开模拟器，以校验应用包');
    const bytes = new Uint8Array(await file.arrayBuffer());
    const entries = directory(bytes);
    const manifest = entries.get('manifest.json');
    check(manifest?.name === 'manifest.json' && manifest.content.length <= 16384, '应用包缺少有效清单');
    const info = JSON.parse(text.decode(manifest.content));
    check(info?.format === 'zectrix.app' && info.format_version === 1, '应用包格式版本不受支持');
    check(validAppId(info.id) &&
        label(info.name, 80) && label(info.version, 40) && version(info.version_code) && version(info.min_framework) &&
        typeof info.default_locale === 'string' && info.default_locale === info.default_locale.trim() && info.default_locale.length <= 35 &&
        /^[a-zA-Z]{2,8}(?:-[a-zA-Z0-9]{1,8})*$/.test(info.default_locale) &&
        [2, 4].includes(info.gray_levels) && Array.isArray(info.orientations) && info.orientations.length >= 1 &&
        info.orientations.length <= 2 && new Set(info.orientations).size === info.orientations.length &&
        info.orientations.every(value => value === 'portrait' || value === 'landscape'), '应用包清单无效');
    check(info.preview_abi === ABI_NAME && info.abi_version === ABI_VERSION &&
        info.min_framework >= MIN_FRAMEWORK_VERSION,
        '应用包的预览 ABI 不受支持，请用当前 NOTE SDK 重新构建和打包');
    if (info.min_framework > FRAMEWORK_VERSION) throw new FrameworkUpdateRequired();
    check(Number.isInteger(info.heap_bytes) && info.heap_bytes >= 0 && info.heap_bytes <= MAX_HEAP_BYTES,
        'App 实例堆超出预算或清单未声明');
    check(Array.isArray(info.targets), '应用包目标清单无效');
    const targets = info.targets.filter(target => target?.series === 'note' && target.model === 'zectrix-note');
    check(targets.length === 1, '此应用不支持当前机型或目标重复');
    const {native, simulator} = targets[0];
    const getEntry = name => typeof name === 'string' && entries.get(name.toLowerCase())?.name === name ?
        entries.get(name.toLowerCase()) : undefined;
    const elf = getEntry(native)?.content;
    const wasm = getEntry(simulator)?.content;
    check(elf && native.endsWith('.elf') && elf.length >= 52 &&
        [0x7f, 69, 76, 70, 1, 1, 1].every((byte, i) => elf[i] === byte) &&
        elf[16] === 3 && elf[17] === 0 && elf[18] === 94 && elf[19] === 0,
        '应用包需要由 project_elf() 生成的 Xtensa ET_DYN ELF');
    check(wasm && simulator.endsWith('.wasm'), '应用缺少当前机型的 Wasm 载荷');
    const icon = getEntry(APP_ICON)?.content;
    check(!icon || icon.length === APP_ICON_BYTES, '应用图标的黑白点阵无效');
    check(info.sha256 && Object.keys(info.sha256).length === entries.size - 1, '应用包摘要目录无效');
    for (const {name, content} of entries.values()) {
        if (name === 'manifest.json') continue;
        check(Object.hasOwn(info.sha256, name) && info.sha256[name] === await digest(content), `条目 SHA-256 不符：${name}`);
    }
    const assets = installedMetadata ? undefined : [...entries.values()].filter(({name}) => name.startsWith('assets/'))
        .map(({name, content}) => ({path: name.slice(7), content, digest: info.sha256[name]}))
        .sort((a, b) => a.path < b.path ? -1 : Number(a.path > b.path));
    return {info, icon: icon?.slice(), assets,
        module: installedMetadata ? undefined : await compilePreviewModule(wasm, info.preview_abi),
        sha256: await digest(bytes)};
}
