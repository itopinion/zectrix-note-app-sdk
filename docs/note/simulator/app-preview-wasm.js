import {ABI_NAME, MAX_WASM_FUNCTIONS, MAX_WASM_PAGES} from './app-abi.js';

function validateMemory(wasm) {
    if (wasm.length < 8 || ![0, 97, 115, 109, 1, 0, 0, 0].every((byte, i) => wasm[i] === byte)) {
        throw new Error('Wasm 文件头无效');
    }
    let cursor = 8;
    let limit = wasm.length;
    let memory = false;
    function byte() {
        if (cursor >= limit) throw new Error('Wasm 区段越界');
        return wasm[cursor++];
    }
    function integer() {
        let value = 0;
        for (let shift = 0; shift <= 28; shift += 7) {
            const next = byte();
            value += (next & 127) * 2 ** shift;
            if (next < 128 && value <= 0xffffffff) return value;
        }
        throw new Error('Wasm 区段整数无效');
    }
    function bounded(maximum, resource) {
        if (byte() !== 1) throw new Error(`Wasm ${resource}必须声明上限`);
        const initial = integer();
        const max = integer();
        if (initial > max || max > maximum) throw new Error(`Wasm ${resource}超出预览预算（最多 ${maximum}）`);
    }
    while (cursor < wasm.length) {
        const section = byte();
        const length = integer();
        const end = cursor + length;
        if (end > wasm.length) throw new Error('Wasm 区段越界');
        if (section === 4 || section === 5) {
            limit = end;
            if (integer() !== 1) throw new Error('预览仅支持一块 Wasm 内存和一张函数表');
            if (section === 4 && byte() !== 0x70) throw new Error('Wasm 函数表类型不受支持');
            if (section === 4) bounded(MAX_WASM_FUNCTIONS, '函数表项数');
            else bounded(MAX_WASM_PAGES, '线性内存页数');
            if (cursor !== end) throw new Error('Wasm 内存或表声明无效');
            if (section === 5) memory = true;
            limit = wasm.length;
        }
        cursor = end;
    }
    if (!memory) throw new Error('缺少 Wasm 内存声明');
}

export async function compilePreviewModule(wasm, abi) {
    if (abi !== ABI_NAME) throw new Error('应用 ABI 不受支持');
    validateMemory(wasm);
    const module = await WebAssembly.compile(wasm);
    if (WebAssembly.Module.imports(module).length) throw new Error('应用 Wasm 不能依赖外部导入');
    const exports = new Map(WebAssembly.Module.exports(module).map(({name, kind}) => [name, kind]));
    for (const name of ['note_app_buffer', 'note_app_run']) {
        if (exports.get(name) !== 'function') throw new Error(`缺少有效的 ${name} 入口`);
    }
    if (exports.get('memory') !== 'memory') throw new Error('缺少应用 memory 导出');
    return module;
}
