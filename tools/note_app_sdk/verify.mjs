import {openAsBlob} from 'node:fs';
import {readFile} from 'node:fs/promises';
import {basename} from 'node:path';
import {ABI_NAME} from '../../docs/note/simulator/app-abi.js';
import {compilePreviewModule} from '../../docs/note/simulator/app-preview-wasm.js';
import {readZxa} from '../../docs/note/simulator/zxa.js';

const wasmOnly = process.argv[2] === '--wasm';
const path = process.argv[wasmOnly ? 3 : 2];
try {
    if (wasmOnly) {
        await compilePreviewModule(await readFile(path), ABI_NAME);
    } else {
        const blob = await openAsBlob(path);
        const app = await readZxa({
            name: basename(path),
            size: blob.size,
            arrayBuffer: () => blob.arrayBuffer(),
        });
        console.log(`${app.info.id} ${app.info.version} (${app.info.preview_abi})`);
        for (const [name, digest] of Object.entries(app.info.sha256)) {
            console.log(`${digest}  ${name}`);
        }
        console.log(`${app.sha256}  ${path}`);
    }
} catch (error) {
    console.error(`${path}: ${error.message}`);
    process.exitCode = 1;
}
