// File I/O for the offline page. Audio and pixel operations run in Rust.
const memoryLimit = 32 * 1024 * 1024
const isReport = kind => kind === 'silence' || kind === 'peak'
const isImage = kind => ['mosaic', 'blur', 'key'].includes(kind)

function validateSource({ kind, file, bed, channels, width, height, region }) {
  if (!file?.size) throw new Error('비어 있지 않은 원본 파일을 선택하세요.')
  if (isImage(kind) && width * height > 64000000) throw new Error('한 프레임은 6,400만 픽셀까지 처리할 수 있습니다.')
  if (region && (region[0] + region[2] > width || region[1] + region[3] > height)) {
    throw new Error('선택 영역이 프레임을 벗어납니다. 시작 좌표와 영역 크기를 확인하세요.')
  }
  const frame = isImage(kind) ? width * height * 4 : channels * 4
  if (file.size % frame) throw new Error(isImage(kind)
    ? '프레임 크기와 파일 용량이 맞지 않습니다. RGBA8의 너비와 높이를 확인하세요.'
    : '채널 수와 파일 용량이 맞지 않습니다. f32le 원본과 채널 수를 확인하세요.')
  if (kind === 'duck' && (!bed?.size || bed.size % frame)) {
    throw new Error('원음과 채널 수가 같은 f32le 배경음을 선택하세요.')
  }
  for (const input of [file, kind === 'duck' && bed]) {
    if (input && /\.(mp[34]|mov|mkv|webm|ogg|flac|aac|m4a|wav|png|jpe?g|gif|webp)$/i.test(input.name)) {
      throw new Error('원시 데이터 파일이 필요합니다. 오디오는 f32le, 이미지는 RGBA8을 선택하세요.')
    }
  }
}

async function renderFile(tools, job, signal, report) {
  validateSource(job)
  const { kind, file } = job
  const extension = isReport(kind) ? 'json' : isImage(kind) ? 'rgba' : 'f32le'
  const name = file.name.replace(/\.[^.]+$/, '') + '-' + kind + '.' + extension
  const parts = []
  let writer
  if (!isReport(kind) && file.size > memoryLimit) {
    if (!window.showSaveFilePicker) {
      throw new Error('32 MiB를 넘는 결과는 파일에 직접 저장할 수 있는 브라우저 또는 reeltools CLI를 사용하세요.')
    }
    const destination = await window.showSaveFilePicker({ suggestedName: name })
    if ([file.name, job.bed?.name].includes(destination.name)) throw new Error('원본과 다른 이름으로 저장하세요.')
    writer = await destination.createWritable()
  }
  const write = chunk => writer ? writer.write(chunk) : parts.push(new Blob([chunk]))
  try {
    const process = isImage(kind) ? processFrames : processAudio
    const result = await process(tools, job, signal, report, write)
    signal.throwIfAborted()
    if (writer) await writer.close()
    const type = isReport(kind) ? 'application/json' : 'application/octet-stream'
    return { ...result, name, extension, data: writer ? null : new Blob(parts, { type }) }
  } catch (error) {
    if (writer) await writer.abort()
    throw error
  }
}

async function processAudio(tools, job, signal, report, write) {
  const { kind, file, rate, channels, bed } = job
  const result = { duration: file.size / 4 / channels / rate, wave: new Float32Array(480), gaps: [] }
  const stride = 4096 * channels * 4
  const bytes = Math.floor(1048576 / stride) * stride
  const passes = kind === 'normalize' ? 2 : 1
  const scan = tools.audio(rate, channels)
  for (let pass = 0; pass < passes; pass++) {
    const analysing = isReport(kind) || pass + 1 < passes
    const mixer = analysing ? null : tools.audio(rate, channels, {
      gate: kind === 'gate', duck: kind === 'duck', gain: scan.gain,
    })
    for (let start = 0; start < file.size; start += bytes) {
      signal.throwIfAborted()
      const end = Math.min(start + bytes, file.size)
      const pcm = new Float32Array(await file.slice(start, end).arrayBuffer())
      if (analysing) {
        const gaps = scan.scan(pcm)
        if (kind === 'silence') result.gaps.push(...gaps)
      } else {
        const backing = kind === 'duck' ? await backgroundBlock(bed, start, end) : undefined
        mixer.process(pcm, backing, pcm)
        await write(pcm)
      }
      if (pass === passes - 1) sampleWaveform(result.wave, pcm, start / 4, file.size / 4)
      report((pass + end / file.size) / passes)
    }
  }
  if (isReport(kind)) {
    await write(JSON.stringify(kind === 'silence' ? result.gaps : { peak: scan.peak, gain: scan.gain }))
  }
  return { ...result, peak: scan.peak, gain: scan.gain }
}

async function backgroundBlock(file, start, end) {
  const pcm = new Float32Array(await file.slice(start, end).arrayBuffer())
  if (pcm.byteLength === end - start) return pcm
  const padded = new Float32Array((end - start) / 4)
  padded.set(pcm)
  return padded
}

function sampleWaveform(wave, samples, start, length) {
  const step = length / wave.length
  for (let i = 0; i < samples.length;) {
    const bin = Math.min(wave.length - 1, Math.floor((i + start) / step))
    const end = Math.min(samples.length, Math.max(i + 1, Math.ceil((bin + 1) * step) - start))
    let peak = wave[bin]
    for (; i < end; i++) peak = Math.max(peak, Math.abs(samples[i]))
    if (!Number.isFinite(peak)) throw new Error('유효한 숫자가 아닌 오디오 샘플이 있습니다. f32le 형식을 확인하세요.')
    wave[bin] = peak
  }
}

async function processFrames(tools, job, signal, report, write) {
  const { file, kind, width, height, amount, key } = job
  const filter = kind === 'key'
    ? tools.filter(width, height, key, 1, job.region)
    : tools.filter(width, height, kind, amount, job.region)
  const frame = width * height * 4
  const bytes = Math.max(1, Math.floor(1048576 / frame)) * frame
  for (let start = 0; start < file.size; start += bytes) {
    signal.throwIfAborted()
    const pixels = new Uint8ClampedArray(await file.slice(start, start + bytes).arrayBuffer())
    for (let i = 0; i < pixels.length; i += frame) {
      const data = pixels.subarray(i, i + frame)
      if (start + i === 0) preview('before', data, width, height)
      filter(data, data)
      if (start + i === 0) preview('after', data, width, height)
    }
    await write(pixels)
    report((start + pixels.byteLength) / file.size)
  }
  return { frames: file.size / frame }
}

// Keep previews small even when the working frame is 4K or larger.
function preview(id, pixels, width, height) {
  const canvas = document.getElementById(id)
  const step = Math.ceil(Math.max(width, height) / 960)
  canvas.width = Math.ceil(width / step)
  canvas.height = Math.ceil(height / step)
  const ctx = canvas.getContext('2d')
  if (step === 1) return ctx.putImageData(new ImageData(pixels, width, height), 0, 0)
  const small = ctx.createImageData(canvas.width, canvas.height)
  const source = new Uint32Array(pixels.buffer, pixels.byteOffset, pixels.length / 4)
  const dest = new Uint32Array(small.data.buffer)
  let i = 0
  for (let y = 0; y < height; y += step) {
    for (let x = 0; x < width; x += step) dest[i++] = source[y * width + x]
  }
  ctx.putImageData(small, 0, 0)
}
