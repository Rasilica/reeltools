import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFile } from 'node:fs/promises'
const { chromium, firefox, webkit } = createRequire(import.meta.url)('playwright')
const url = new URL('../target/browser/reeltools.html', import.meta.url).href
const raw = (name, data) => ({ name, mimeType: 'application/octet-stream', buffer: Buffer.from(data.buffer) })

async function save(page) {
  const event = page.waitForEvent('download')
  await page.locator('#download').click()
  const download = await event
  return readFile(await download.path())
}

for (const [name, engine] of Object.entries({ chrome: chromium, firefox, webkit })) {
  test(name + ' runs the offline workbench, uses local inputs and recovers after a bad frame', async () => {
    const browser = await engine.launch(name === 'chrome' ? { channel: 'chrome', args: ['--mute-audio'] } : {})
    try {
      const page = await browser.newPage({ viewport: { width: 1280, height: 820 }, offline: true })
      page.setDefaultTimeout(8000)
      const errors = []
      page.on('pageerror', e => errors.push(e.message))
      page.on('request', request => { if (/^https?:/.test(request.url())) errors.push(request.url()) })
      await page.goto(url)
      await page.locator('#download').waitFor()
      assert.deepEqual(JSON.parse(await save(page)), [[1.75, 3.05], [4.95, 6.65]])
      if (name === 'chrome') {
        const wave = () => page.locator('#wave').evaluate(canvas => canvas.toDataURL())
        const before = await wave()
        await page.emulateMedia({ colorScheme: 'dark' })
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))))
        assert.notEqual(await wave() === before, true, 'redraw the waveform on dark mode change')
        await page.setViewportSize({ width: 320, height: 750 })
        await page.locator('#detail').scrollIntoViewIfNeeded()
        assert.equal(await page.locator('#detail').evaluate(e => e.getBoundingClientRect().bottom <= innerHeight), true)
        assert.equal(await page.locator('header').count(), 1)
        await page.setViewportSize({ width: 1280, height: 820 })
      }
      const signal = new Float32Array(16001)
      signal[7999] = -0.5
      signal[16000] = 0.25
      await page.locator('#input').setInputFiles(raw('speech.f32le', signal))
      await page.fill('#rate', '8000')
      await page.fill('#channels', '1')
      await page.click('#run')
      assert.deepEqual(JSON.parse(await save(page)), [[1.15, 1.85]])
      await page.click('[data-tool="peak"]')
      await page.click('#run')
      assert.deepEqual(JSON.parse(await save(page)), { peak: 0.5, gain: 1.78 })
      for (const command of ['normalize', 'gate', 'duck']) {
        await page.click('[data-tool="' + command + '"]')
        if (command === 'duck') {
          await page.locator('#backing').setInputFiles(raw('bed.f32le', new Float32Array(100).fill(0.2)))
        }
        await page.click('#run')
        const output = await save(page)
        assert.equal(output.length, signal.byteLength)
        if (command === 'normalize') assert.equal(output.readFloatLE(7999 * 4), Math.fround(-0.89))
        if (command === 'gate') assert.ok(Math.abs(output.readFloatLE(7999 * 4)) < 0.5)
        if (command === 'duck') assert.equal(output.readFloatLE(0), Math.fround(0.2))
      }
      await page.click('[data-tool="mosaic"]')
      await page.locator('#input').setInputFiles(raw('bad.rgba', new Uint8Array(7)))
      await page.fill('#width', '2')
      await page.fill('#height', '1')
      await page.click('#run')
      await page.locator('#error').waitFor()
      assert.equal(await page.locator('#download').isVisible(), false)
      await page.locator('#input').setInputFiles(raw('frame.rgba', Uint8Array.of(0,255,0,255, 0,0,255,96)))
      await page.fill('#amount', '2')
      await page.click('#run')
      assert.deepEqual([...(await save(page))], [0,128,128,255, 0,128,128,96])
      await page.click('[data-tool="blur"]')
      await page.click('#run')
      assert.deepEqual([...(await save(page))], [0,128,128,255, 0,128,128,96])
      await page.click('[data-tool="key"]')
      await page.click('#run')
      assert.deepEqual([...(await save(page))], [0,255,0,0, 0,0,255,96])
      await page.check('#limit')
      await page.fill('#left', '1')
      await page.fill('#top', '0')
      await page.fill('#area-width', '1')
      await page.fill('#area-height', '1')
      await page.click('#run')
      assert.deepEqual([...(await save(page))], [0,255,0,255, 0,0,255,96])
      await page.fill('#area-width', '2')
      await page.click('#run')
      await page.waitForSelector('#error')
      assert.equal(await page.isVisible('#download'), false)
      await page.fill('#area-width', '1')
      await page.selectOption('#key', 'blue')
      await page.click('#run')
      assert.deepEqual([...(await save(page))], [0,255,0,255, 0,0,255,0])
      await page.setViewportSize({ width: 390, height: 844 })
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true)
      await page.selectOption('#tool', 'silence')
      await page.click('#example')
      await page.locator('#download').waitFor()
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true)
      await page.setViewportSize({ width: 1280, height: 820 })
      await page.click('[data-tool="duck"]')
      await page.waitForSelector('#download')
      await page.locator('#backing').setInputFiles(raw('my-bed.f32le', new Float32Array(10).fill(0.1)))
      await page.locator('#input').setInputFiles(raw('voice.f32le', new Float32Array(10)))
      assert.equal(await page.textContent('#bedname'), 'my-bed.f32le')
      await page.click('#run')
      assert.equal((await save(page)).readFloatLE(), Math.fround(0.1))
      assert.deepEqual(errors, [])
    } finally {
      await browser.close()
    }
  })
}

test('large files are streamed and cancellation drops the incomplete destination', async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--mute-audio'] })
  try {
    const page = await browser.newPage({ offline: true })
    page.setDefaultTimeout(8000)
    await page.goto(url)
    await page.waitForSelector('#download')
    await page.click('[data-tool="gate"]')
    await page.waitForSelector('#download')
    await page.evaluate(() => {
      const transfer = new DataTransfer()
      const part = new Float32Array(262144).fill(0.5)
      transfer.items.add(new File(Array(33).fill(part), 'voice.f32le'))
      const input = document.getElementById('input')
      input.files = transfer.files
      input.dispatchEvent(new Event('change'))
      window.showSaveFilePicker = undefined
    })
    await page.click('#run')
    assert.match(await page.textContent('#error'), /32 MiB/)
    await page.evaluate(() => {
      window.saves = []
      window.showSaveFilePicker = async ({ suggestedName: name }) => ({
        name,
        async createWritable() {
          const state = { size: 0, chunks: 0, name, done: false, aborted: false }
          window.saves.push(state)
          return {
            async write(data) {
              if (data[0] !== 0.5 || data.byteLength > 1048576) throw Error('bad block')
              state.size += data.byteLength
              state.chunks++
              if (window.saves.length === 1) await new Promise(resolve => { window.resume = resolve })
            },
            async close() { state.done = true },
            async abort() { state.aborted = true },
          }
        },
      })
    })
    await page.click('#run')
    await page.waitForFunction(() => !!window.resume)
    assert.equal(await page.isDisabled('#choose'), true)
    await page.click('#cancel')
    await page.evaluate(() => window.resume())
    await page.waitForFunction(() => window.saves[0].aborted)
    assert.equal(await page.isVisible('#download'), false)
    assert.match(await page.textContent('#status'), /취소/)
    await page.click('#run')
    await page.waitForSelector('#result')
    assert.deepEqual(await page.evaluate(() => window.saves), [
      { size: 1048576, chunks: 1, name: 'voice-gate.f32le', done: false, aborted: true },
      { size: 33 * 1048576, chunks: 33, name: 'voice-gate.f32le', done: true, aborted: false },
    ])
    assert.equal(await page.isVisible('#download'), false)
    assert.equal(await page.isEnabled('#choose'), true)
  } finally { await browser.close() }
})
