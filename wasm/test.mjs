// Run with node wasm/test.mjs path/to/lab.wasm
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const {instance,module} = await WebAssembly.instantiate(readFileSync(process.argv[2]), {});
assert.deepEqual(WebAssembly.Module.imports(module), []);
const {clear,push,run,get} = instance.exports;
function evaluate(text) {
    clear();
    for (const byte of new TextEncoder().encode(text)) push(byte);
    const bytes = new Uint8Array(run());
    for(let i=0;i<bytes.length;i++)bytes[i]=get(i);
    return new TextDecoder('utf-8',{fatal:true}).decode(bytes);
}
assert.match(evaluate('α'.repeat(2049)),/exceeds/);
clear();
push(256);
assert.match(String.fromCharCode(...Array.from({length:run()},(_,i)=>get(i))),/Invalid/);
assert.match(evaluate('1,2,3,4'),/Median +2\.50 ms/);
assert.match(evaluate(Array.from({length:20},(_,i)=>i+1).join('\n')),/p95 +19\.00 ms/);
for(const bad of ['NaN','-1','', '1e400'])assert.match(evaluate(bad),/Enter/);
console.log(evaluate('124, 132, 98, 149, 280, 117, 112, 145'));
