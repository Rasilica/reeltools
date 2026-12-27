const byId = id => document.getElementById(id)
const commands = {
  silence: ['무음 구간 찾기', '1초 이상 조용한 구간에서 양쪽 0.15초를 남기고, 덜어낼 수 있는 부분을 표시합니다.', 'M2 10v4m4-9v14m4-11v8m4-4h3m4-5v10'],
  peak: ['피크 측정', '가장 큰 샘플의 절댓값과 피크 보정에 쓸 배율을 계산합니다.', 'M3 17l5-6 4 3 5-10 4 13M3 21h18'],
  normalize: ['피크 보정', '전체 피크를 측정한 뒤 최대 8배까지 증폭해 목표 피크 0.89에 맞춥니다.', 'M3 6h18M3 18h18M6 10v4m4-6v8m4-5v2m4-4v6'],
  gate: ['잡음 억제', '조용한 부분의 소리를 부드럽게 줄여 녹음 사이에 들리는 잡음을 낮춥니다.', 'M3 12h4m3-5v10m4-14v18m4-13v8m3-4h1'],
  duck: ['배경음 자동 조절', '원음이 커지면 배경음을 낮춥니다. 두 파일을 처음부터 겹쳐 원음 길이로 저장합니다.', 'M2 6h5l4 5h6l4-5M2 18h5l4-4h6l4 4'],
  mosaic: ['모자이크', '모든 프레임을 타일로 나누고 각 타일을 평균 색상으로 채웁니다.', 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z'],
  blur: ['흐림', '모든 프레임에 가로와 세로로 흐림 효과를 적용합니다. 반경이 클수록 더 흐려집니다.', 'M12 3a9 9 0 1 0 0 18M12 3v18m4-17v2m0 5v2m0 5v2m4-12v2m0 4v2'],
  key: ['크로마키', '녹색이나 파란색 배경을 투명하게 만듭니다. 체크무늬는 투명한 부분입니다.', 'M13 3h8v8M21 3L10 14m-4-3a5 5 0 1 0 7 7M3 6V3h3m12 18h3v-3'],
}
const sources = { audio: null, image: null, bed: null }
let kind = 'silence'
let tools, active, plot
const group = () => isImage(kind) ? 'image' : 'audio'
const demo = () => sources[group()].demo && (kind !== 'duck' || sources.bed?.demo)
const seconds = value => Number(value.toFixed(3)) + '초'

function navigation() {
  for (const [image, label] of [[false, '오디오'], [true, '이미지']]) {
    const title = document.createElement('h2')
    title.textContent = label
    byId('rail').append(title)
    const options = document.createElement('optgroup')
    options.label = label
    for (const [id, [name, , path]] of Object.entries(commands)) {
      if (isImage(id) !== image) continue
      const button = document.createElement('button')
      button.type = 'button'
      button.dataset.tool = id
      button.innerHTML = '<svg aria-hidden="true" viewBox="0 0 24 24"><path d="' + path + '"/></svg>'
      button.append(name)
      button.onclick = () => selectTool(id)
      byId('rail').append(button)
      options.append(new Option(name, id))
    }
    byId('tool').append(options)
  }
  byId('tool').onchange = e => selectTool(e.target.value)
}

function exampleAudio() {
  const pcm = new Float32Array(64000)
  const bed = new Float32Array(pcm.length)
  for (let i = 0; i < pcm.length; i++) {
    const quiet = (i >= 12800 && i < 25600) || (i >= 38400 && i < 54400)
    const level = 0.05 + 0.78 * Math.abs(Math.sin(i * 0.00071) * Math.cos(i * 0.00013))
    const signal = Math.sin(i * 0.17) * Math.cos(i * 0.019)
    pcm[i] = quiet ? signal * 0.002 : (signal < 0 ? -1 : 1) * (0.01 + level * Math.abs(signal))
    bed[i] = 0.14 * Math.sin(i * 0.11)
  }
  sources.bed = { file: new File([bed], '예제 배경음.f32le'), demo: true }
  byId('rate').value = 8000
  byId('channels').value = 1
  return new File([pcm], '예제 음성.f32le')
}

function exampleImage() {
  const canvas = document.createElement('canvas')
  byId('width').value = canvas.width = 480
  byId('height').value = canvas.height = 240
  byId('amount').value = 14
  byId('key').value = 'green'
  resetRegion()
  const ctx = canvas.getContext('2d')
  ctx.fillStyle = '#11b84d'
  ctx.fillRect(0, 0, 480, 240)
  ctx.fillStyle = '#ffe599'
  ctx.beginPath()
  ctx.arc(326, 90, 60, 0, 2 * Math.PI)
  ctx.fill()
  for (const [color, x, y] of [['#f5a066', 282, 94], ['#a53c51', 140, 48], ['#252a48', 358, 132]]) {
    ctx.fillStyle = color
    ctx.beginPath()
    ctx.moveTo(x - 205, 240)
    ctx.lineTo(x, y)
    ctx.lineTo(x + 215, 240)
    ctx.fill()
  }
  return new File([ctx.getImageData(0, 0, 480, 240).data], '예제 풍경.rgba')
}

function clearOutput() {
  plot = null
  const link = byId('download')
  if (link.hasAttribute('href')) URL.revokeObjectURL(link.href)
  link.removeAttribute('href')
  byId('result').hidden = byId('error').hidden = true
  byId('status').textContent = ''
}

function refresh() {
  clearOutput()
  const source = sources[group()]
  byId('filename').textContent = source.file.name
  byId('bedname').textContent = sources.bed?.file.name || '배경음 파일을 선택하세요'
  byId('format').textContent = isImage(kind) ? 'RGBA8 · 픽셀당 4바이트' : 'f32le · 32비트 실수 PCM'
  byId('example').hidden = demo()
  byId('run').textContent = isReport(kind) ? '분석하기' : '처리하기'
}

function example() {
  sources[group()] = { file: isImage(kind) ? exampleImage() : exampleAudio(), demo: true }
  refresh()
  run()
}

function showFields(id, show) {
  const box = byId(id)
  box.hidden = !show
  for (const control of box.querySelectorAll('input, select')) control.disabled = !show
}

function resetRegion() {
  byId('limit').checked = false
  showFields('area', false)
}

function toggleRegion() {
  const enabled = byId('limit').checked
  showFields('area', enabled)
  if (!enabled) return
  for (const [dimension, origin] of [['width', 'left'], ['height', 'top']]) {
    const side = byId(dimension).valueAsNumber
    byId(origin).value = Math.floor(side / 4)
    byId('area-' + dimension).value = Math.ceil(side / 2)
  }
}

function selectTool(id) {
  if (active) return
  kind = id
  const image = isImage(id)
  byId('tool').value = id
  for (const button of byId('rail').querySelectorAll('button')) {
    button.setAttribute('aria-pressed', String(button.dataset.tool === id))
  }
  byId('title').textContent = commands[id][0]
  byId('hint').textContent = commands[id][1]
  byId('input').accept = image ? '.rgba,.rgba8,.raw' : '.f32le,.pcm,.f32,.raw'
  showFields('audio-fields', !image)
  showFields('image-fields', image)
  showFields('music', id === 'duck')
  showFields('strength', image && id !== 'key')
  showFields('key-field', id === 'key')
  showFields('region', image)
  showFields('area', image && byId('limit').checked)
  byId('unit').textContent = id === 'blur' ? '반경 (px)' : '타일 (px)'
  if (!sources[group()]) return example()
  refresh()
  if (demo() && byId('form').checkValidity()) run()
}

function waveform({ duration, wave, gaps }) {
  const canvas = byId('wave')
  const ctx = canvas.getContext('2d')
  const style = getComputedStyle(canvas)
  const { width, height } = canvas
  ctx.clearRect(0, 0, width, height)
  ctx.fillStyle = style.getPropertyValue('--mark')
  for (const [left, right] of gaps) {
    const x = left / duration * width
    const w = (right - left) / duration * width
    ctx.globalAlpha = 0.14
    ctx.fillRect(x, 0, w, height)
    ctx.globalAlpha = 1
    ctx.fillRect(x, 0, 4, height)
    ctx.fillRect(x + w - 4, 0, 4, height)
  }
  ctx.fillStyle = style.getPropertyValue('--accent')
  ctx.fillRect(0, height / 2, width, 1)
  for (let i = 0; i < wave.length; i++) {
    const h = Math.max(2, Math.min(wave[i], 1) * (height - 12))
    ctx.fillRect(i * width / wave.length, (height - h) / 2, width / wave.length, h)
  }
  byId('scale').replaceChildren(...[0, 1, 2, 3, 4].map(i => {
    const tick = document.createElement('span')
    tick.textContent = seconds(duration * i / 4)
    return tick
  }))
}

function displayGaps(gaps) {
  const rows = byId('rows')
  rows.replaceChildren()
  for (const [i, [from, to]] of gaps.slice(0, 10).entries()) {
    const row = rows.insertRow()
    for (const value of [String(i + 1), seconds(from), seconds(to), seconds(to - from)]) {
      row.insertCell().textContent = value
    }
  }
  const total = gaps.reduce((sum, [from, to]) => sum + to - from, 0)
  byId('summary').textContent = gaps.length ? '무음 ' + gaps.length + '곳 · 총 ' + seconds(total) : '덜어낼 무음 구간이 없습니다'
  byId('detail').textContent = (gaps.length > 10 ? '처음 10개만 표시합니다. ' : '') +
    (gaps.length ? '붉게 표시한 구간의 시작과 끝을 초 단위로 저장합니다.' : '시작과 끝의 무음은 제외합니다.')
}

function display(result) {
  const link = byId('download')
  link.hidden = !result.data
  if (result.data) {
    link.href = URL.createObjectURL(result.data)
    link.download = result.name
    link.textContent = result.extension.toUpperCase() + ' 저장'
  }
  byId('plot').hidden = isImage(kind)
  byId('pictures').hidden = !isImage(kind)
  byId('table').hidden = kind !== 'silence' || !result.gaps.length
  if (!isImage(kind)) {
    const { duration, wave, gaps } = result
    plot = { duration, wave, gaps }
    waveform(plot)
  }
  if (kind === 'silence') displayGaps(result.gaps)
  else if (kind === 'peak') {
    byId('summary').textContent = '피크 ' + Number(result.peak.toPrecision(5))
    byId('detail').textContent = '권장 보정 배율은 ' + Number(result.gain.toPrecision(5)) + '배입니다.'
  } else {
    byId('summary').textContent = commands[kind][0] + ' 완료'
    const message = isImage(kind)
      ? (result.frames === 1 ? '' : '전체 ' + result.frames + '프레임 중 첫 장을 표시합니다.')
      : '처리한 오디오 길이는 ' + seconds(result.duration) + '입니다.'
    byId('detail').textContent = message + (result.data ? '' : ' 선택한 파일에 저장했습니다.')
  }
  byId('result').hidden = false
}

function lock(busy) {
  byId('busy').hidden = !busy
  byId('controls').disabled = byId('tool').disabled = busy
  for (const button of byId('rail').querySelectorAll('button')) button.disabled = busy
  byId('progress').value = 0
}

async function run() {
  if (!tools || active) return
  clearOutput()
  active = new AbortController()
  lock(true)
  const job = { kind, file: sources[group()].file, bed: kind === 'duck' ? sources.bed?.file : undefined, key: byId('key').value }
  for (const id of ['rate', 'channels', 'width', 'height', 'amount']) job[id] = byId(id).valueAsNumber
  if (isImage(kind) && byId('limit').checked) {
    job.region = ['left', 'top', 'area-width', 'area-height'].map(id => byId(id).valueAsNumber)
  }
  try {
    const result = await renderFile(tools, job, active.signal, value => { byId('progress').value = value })
    display(result)
  } catch (error) {
    if (error.name === 'AbortError') byId('status').textContent = '처리를 취소했습니다.'
    else {
      byId('error').textContent = error instanceof RangeError ? '파일 형식과 입력한 수치를 확인하세요.' : error.message
      byId('error').hidden = false
    }
  } finally {
    active = null
    lock(false)
  }
}

function bindFiles(button, input, background) {
  const picker = byId(input)
  byId(button).onclick = () => picker.click()
  picker.onchange = () => {
    const file = picker.files[0]
    if (!file) return
    if (background) sources.bed = { file, demo: false }
    else {
      if (isImage(kind)) resetRegion()
      else if (sources.bed?.demo) sources.bed = null
      sources[group()] = { file, demo: false }
    }
    picker.value = ''
    refresh()
  }
}

try {
  tools = await loadReelTools(binary)
  navigation()
  bindFiles('choose', 'input', false)
  bindFiles('choose-bed', 'backing', true)
  byId('form').onsubmit = event => { event.preventDefault(); run() }
  byId('form').oninput = () => { clearOutput(); byId('example').hidden = false }
  byId('limit').onchange = toggleRegion
  byId('example').onclick = example
  byId('cancel').onclick = () => active?.abort()
  document.addEventListener('keydown', event => { if (event.key === 'Escape') active?.abort() })
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { if (plot) waveform(plot) })
  selectTool('silence')
} catch (error) {
  byId('status').textContent = '처리 엔진을 열지 못했습니다. WebAssembly를 지원하는 브라우저에서 파일을 다시 열어 주세요.'
  console.error(error)
}
