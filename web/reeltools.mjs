// Each stream owns its own WebAssembly instance. The compiled module is shared.
const integer = n => Number.isInteger(n) && n >= 0 && n <= 0xffff_ffff
const rgba = a => a instanceof Uint8Array || a instanceof Uint8ClampedArray

export async function loadReelTools(source) {
  if (source === undefined) {
    const response = await fetch(new URL('./reeltools.wasm', import.meta.url))
    if (!response.ok) throw new Error(`Failed to load reeltools.wasm (HTTP ${response.status})`)
    source = await response.arrayBuffer()
  }
  const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source)
  return {
    audio(rate, channels, options) {
      return audio(new WebAssembly.Instance(module).exports, rate, channels, options)
    },
    filter(width, height, effect, amount = 1, region = [0, 0, width, height]) {
      const wasm = new WebAssembly.Instance(module).exports
      const mode = ['mosaic', 'blur', 'green', 'blue'].indexOf(effect)
      if (!Array.isArray(region) || region.length !== 4 || mode < 0 ||
          ![width, height, amount, ...region].every(integer)) throw new RangeError('Invalid RGBA filter')
      const ptr = wasm.rt_frame(width, height, mode, amount, ...region)
      if (!ptr) throw new RangeError('Invalid frame size, region or effect strength')
      const size = width * height * 4
      const frame = new Uint8ClampedArray(wasm.memory.buffer, ptr, size)
      return (pixels, output) => {
        if (!rgba(pixels) || pixels.length !== size ||
            (output !== undefined && (!rgba(output) || output.length !== size))) {
          throw new RangeError('Expected one packed RGBA8 frame')
        }
        frame.set(pixels)
        if (!wasm.rt_apply()) throw new RangeError('Could not process the frame')
        if (output === undefined) return frame.slice()
        output.set(frame)
        return output
      }
    },
  }
}

function audio(wasm, rate, channels, { gate = false, duck = false, gain = 1 } = {}) {
  if (!integer(rate) || !integer(channels) || typeof gate !== 'boolean' || typeof duck !== 'boolean' ||
      !Number.isFinite(gain) || !wasm.rt_audio(rate, channels, gate, duck, gain)) {
    throw new RangeError('Invalid audio format or settings')
  }
  const capacity = 4096 * channels
  const [input, bed, result] = [0, 1, 2].map(i => new Float32Array(wasm.memory.buffer, wasm.rt_buffer(i), capacity))
  let next = 0
  function check(samples) {
    if (!(samples instanceof Float32Array) || samples.length % channels) {
      throw new RangeError('Expected complete interleaved f32 frames')
    }
  }
  return {
    get peak() { return wasm.rt_peak() },
    get gain() { return wasm.rt_gain() },
    scan(samples, start = next) {
      check(samples)
      if (!Number.isSafeInteger(start) || start < 0 || !Number.isSafeInteger(start + samples.length / channels)) {
        throw new RangeError('Invalid starting sample frame')
      }
      const gaps = []
      for (let offset = 0; offset < samples.length; offset += capacity) {
        const part = samples.length <= capacity ? samples : samples.subarray(offset, offset + capacity)
        input.set(part)
        const count = wasm.rt_scan(start + offset / channels, part.length)
        if (count < 0) throw new RangeError('Could not analyse this block')
        if (count === 0) continue
        const times = new Float64Array(wasm.memory.buffer, wasm.rt_buffer(3), count)
        for (let i = 0; i < count; i += 2) gaps.push([times[i], times[i + 1]])
      }
      next = start + samples.length / channels
      return gaps
    },
    process(original, background, output) {
      check(original)
      for (const other of [background, output]) {
        if (other !== undefined && (!(other instanceof Float32Array) || other.length !== original.length)) {
          throw new RangeError('PCM block lengths must match')
        }
      }
      if (output !== undefined) {
        for (const source of [original, background]) {
          if (source?.buffer === output.buffer && source.byteOffset !== output.byteOffset &&
              Math.abs(source.byteOffset - output.byteOffset) < output.byteLength) {
            throw new RangeError('A PCM target may be identical to an input but must not partially overlap it')
          }
        }
      }
      const target = output ?? new Float32Array(original.length)
      for (let offset = 0; offset < original.length; offset += capacity) {
        const end = Math.min(offset + capacity, original.length)
        input.set(original.length <= capacity ? original : original.subarray(offset, end))
        if (background !== undefined) bed.set(original.length <= capacity ? background : background.subarray(offset, end))
        if (!wasm.rt_mix(end - offset, background !== undefined)) throw new RangeError('Invalid PCM samples')
        target.set(end - offset === capacity ? result : result.subarray(0, end - offset), offset)
      }
      return target
    },
  }
}
