import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { loadReelTools } from '../web/reeltools.mjs'

const binary = await readFile(new URL('../target/wasm32-unknown-unknown/release/reeltools_web.wasm', import.meta.url))
const tools = await loadReelTools(binary)

test('independent analysers keep separate clocks and report gaps in seconds', () => {
  const one = tools.audio(4000, 2), two = tools.audio(4000, 2)
  const a = new Float32Array(8192), b = new Float32Array(8192)
  a[7999] = -0.5
  b[(8000 - 4096) * 2] = 0.25
  assert.deepEqual(one.scan(a), [])
  assert.deepEqual(two.scan(b), [])
  assert.deepEqual(one.scan(b), [[1.15, 1.85]])
  assert.equal(one.peak, 0.5)
  assert.equal(one.gain, 1.78)
  assert.equal(two.peak, 0.25)
  assert.deepEqual(one.scan(b, 15000), [])
  const many = tools.audio(100, 1)
  const samples = new Float32Array(4096)
  for (let i = 0; i < samples.length; i += 101) samples[i] = 0.25
  assert.equal(many.scan(samples).length, 40)
})

test('gain, ducking and gate work on reused buffers without changing inputs', () => {
  const fx = tools.audio(48000, 2, { gain: 2, gate: true, duck: true })
  const voice = new Float32Array(8192).fill(0.1)
  const music = new Float32Array(8192).fill(0.2)
  const result = new Float32Array(8192)
  assert.equal(fx.process(voice, music, result), result)
  fx.process(voice, music, result)
  assert.ok(Math.abs(result.at(-1) - 0.25) < 0.002)
  assert.equal(voice[0], Math.fround(0.1))
  assert.equal(music[1], Math.fround(0.2))
  const normalized = tools.audio(44100, 1, { gain: 1.78 })
  assert.equal(normalized.process(Float32Array.of(0.5))[0], Math.fround(0.89))
})

test('RGBA output is owned, optional targets are reused and region boundaries are strict', () => {
  const data = Uint8ClampedArray.of(0,255,0,255, 0,0,255,90, 255,0,0,24)
  const green = tools.filter(3, 1, 'green')
  const keyed = green(data)
  assert.equal(keyed[3], 0)
  assert.equal(data[3], 255)
  const blue = tools.filter(3, 1, 'blue')
  assert.equal(blue(data)[7], 0)
  for (const name of ['blur', 'mosaic']) {
    const apply = tools.filter(3, 1, name, 2, [1, 0, 2, 1])
    const out = new Uint8Array(12)
    assert.equal(apply(data, out), out)
    assert.deepEqual([...out], [0,255,0,255, 128,0,128,90, 128,0,128,24])
  }
  assert.equal(keyed[7], 90)
})

test('large JS arrays span many internal blocks and the last partial window', () => {
  const scan = tools.audio(48000, 2)
  const source = new Float32Array(2 * 96001)
  source[47999 * 2 + 1] = -0.5
  source[96000 * 2] = 0.25
  assert.deepEqual(scan.scan(source), [[1.15, 1.85]])
  const fx = tools.audio(48000, 2, { gain: scan.gain })
  const output = fx.process(source)
  assert.equal(output.length, source.length)
  assert.equal(output.at(-2), Math.fround(0.445))
  assert.equal(output[47999 * 2 + 1], Math.fround(-0.89))
  assert.equal(source.at(-2), 0.25)
})

test('an overlapping destination must not overwrite the next input block', () => {
  const stream = tools.audio(8000, 1, { gain: 2 })
  const storage = new Float32Array(8194).fill(0.2)
  const original = storage.subarray(0, -1)
  const output = storage.subarray(1)
  assert.throws(() => stream.process(original, undefined, output), RangeError)
  assert.throws(() => stream.process(original.slice(), original, output), RangeError)
  assert.equal(storage[1], Math.fround(0.2))
  assert.equal(stream.process(original, undefined, original), original)
  assert.equal(storage[4096], Math.fround(0.4))
})

test('prevent JS integer wrapping, partial blocks and wrong pixel formats at the boundary', () => {
  const audio = tools.audio(48000, 2)
  const key = tools.filter(1, 1, 'blue')
  for (const fail of [
    () => tools.audio(48000, 0), () => tools.audio(2 ** 32 + 48000, 1),
    () => tools.audio(48000, 1, { gain: NaN }), () => tools.audio(48000, 1, { duck: 1 }),
    () => audio.scan(new Float32Array(3)), () => audio.scan(new Float32Array(2), -1),
    () => audio.process(Float32Array.of(0, NaN)), () => audio.process(new Float32Array(2), new Float32Array(4)),
    () => tools.filter(1, 1, 'blur', 0), () => tools.filter(2, 2, 'key'),
    () => tools.filter(2, 2, 'blur', 2, [1, 1, 2, 2]), () => tools.filter(1, 1, 'green', 1, [0, 0, 1]),
    () => key(new Float32Array(4)), () => key(new Uint8Array(3)),
  ]) assert.throws(fail, RangeError)
})
