// Run after cargo build --locked --release --target wasm32-unknown-unknown.
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { readFile } from 'node:fs/promises'

const file = resolve(process.env.CARGO_TARGET_DIR || fileURLToPath(new URL('./target/', import.meta.url)), 'wasm32-unknown-unknown/release/webpnt_terminal.wasm')
const { instance } = await WebAssembly.instantiate(await readFile(file), {})
const wasm = instance.exports
const frame = input => {
  const bytes = new TextEncoder().encode(JSON.stringify(input))
  const ptr = wasm.reserve_input(bytes.length)
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes)
  const length = wasm.render_frame()
  const data = new Uint8Array(wasm.memory.buffer, wasm.output_ptr(), length)
  const result = JSON.parse(new TextDecoder().decode(data))
  assert(!result.error, result.error)
  return result
}
const key = (key, mods = 0) => frame({ key, mods })
const text = view => view.runs.map(run => run[2]).join(' ')
const type = s => [...s].map(ch => key(ch)).at(-1)
const init = {name:'Journey', pages:['Overview', 'Plan details', 'Activity details']}
assert.match(text(frame({ init })), /Journey.*Overview/)
assert.match(text(type('gt')), /Plan details/)
assert.match(text(type('gT')), /Overview/)
assert.match(text(type('3gt')), /Activity details/)
const stop = key('X')
assert.equal(stop.effect, null)
assert.match(text(stop), /no active run/)
assert.match(text(key('?')), /next or previous view/)
key('Escape')
type('1gt')
const lines = Array.from({length:55}, (_, i) => 'Line ' + i)
frame({ update: { ...init, pages:[lines.join('\n'), '', ''] } })
type('/Line 50')
assert.match(text(key('Enter')), /Line 50/)
assert.match(text(type('gg')), /Line 0/)
assert.match(text(key('G')), /Line 54/)
assert.match(text(type('2gt')), /No local data/)
frame({cols:40,rows:12})
assert(key('q').quit)
console.log('Webpnt terminal smoke passed')
